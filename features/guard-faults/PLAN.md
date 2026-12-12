# Command guard and Stop hook faults: for-loop polls, kill by name, blanket staging, inline comment bodies, skip offers in question cards, the commit cap at pre-push and the review hand-in

Status: Complete

## Outcome + scope

The command guard refuses a `for` loop that sleeps longer than the poll limit, killing processes by name, blanket staging and comment writes with an inline body. A question card that offers a skip the person did not name is refused, and a subagent may not ask the person. Pre-push refuses a branch over 100 commits. A host-session reviewer that took a task cannot end its turn without the hand-in. Non-goals: a `fold` command; helper branches and the check lock in the Stop hook (#999); the subagent rule text (#993, fixed on develop).
Journeys: N/A — Hard Eng has no app screens; the change is the command guard, the Stop hook and the pre-push check.

## Sources + coverage

Sources: issue #963 with its comment, read in full; issue #1117, read in full; issue #993, read in full; issue #1005 with its comment, read in full; issue #964 with its comment, read in full; issue #999, read in full; issue #1066, read in full
Reviewer: Codex gpt-6.2-sol second reader (read-only; only the seven issues with comments and this plan), 12 Dec; 9 points. Fixed in the rows: the exact perl `select` form, per-form refusal and near-miss pairs with the message words, the `-f body="$(cat reply.md)"` form, both comment commands, the Codex limits for comment writes and `kill $(pgrep ...)`, the full #993 line, "Skip local check once" and the coordinator words, the split steps and the shared cap, the standard-input hand-in. Kept with reasons: (1) a `for` loop is refused by its rounds times its sleep against the 30-second line, since the existing bounded retry `for i in 1 2 3; ... sleep 8` stays allowed on purpose; (7) the `fold` command is a new command, not a fix; (8) #999's suggestion says the data is already there, but the code shows the lock holds no owner and no fork point is stored (see its rows)
Deliverables: None

- Issue #963, a `for` loop with `sleep` gets past the poll guard: In scope — A foreground `for i in $(seq 1 50); do ...; sleep 10; done` is refused
- Issue #963 comment, a `for` loop that waits with perl `select`: In scope — A foreground `for` loop that waits with `perl -e 'select(undef,undef,undef,N)'` is refused
- Issue #963 near misses, a `for` loop with no sleep and a `for` loop in a background command: In scope — A `for` loop with no sleep, a short bounded retry, a sleeping `for` loop run in the background and a one-off perl `select` pass
- Issue #1117 item 1, killing by name with `pkill`, `killall` and `kill $(pgrep ...)`: In scope — `pkill`, `killall`, `kill $(pgrep ...)` and `pgrep ... | xargs kill` are refused with "killing by name can stop other agents' processes: stop the process you started, by its PID or session.", and `kill 1234`, `pgrep -f vite` and `grep pkill notes.md` pass
- Issue #1117 item 2, blanket staging with `git add -A`, `--all`, `.` and `git commit -a`: In scope — `git add -A`, `git add --all`, `git add .`, `git commit -a` and `git commit -am` are refused with "stage named paths: `git add <paths>`.", and `git add src/a.py`, `git add ./src/a.py` and `git commit --amend` pass
- Issue #1117 item 3, PR and issue comment writes with an inline body, such as `gh api .../comments -f body="$(cat reply.md)"`: In scope — `gh api .../comments -f body="$(cat reply.md)"`, a `--raw-field body=` write, `gh pr comment --body` and `gh issue comment --body` are refused with "write the comment from a file: `--input <file>` or `-F body=@<file>`.", and `-F body=@file`, `--input file`, `--body-file` and a comment read pass
- Issue #1117 mechanism, Codex gets the same prefixes and the hosts the guard does not reach are named: In scope — The Codex rules file forbids the `pkill`, `killall`, `git add -A`, `git add --all`, `git add .` and `git commit -a` prefixes and its note names what a prefix cannot catch: `kill $(pgrep ...)`, a later blanket flag and inline comment bodies
- Issue #993, the installed subagent rule tells agents to poll in the foreground: In scope — The installed subagent rule says "never end your turn while the run is going; wait for the host's end notice of a background run"
- Issue #1005 suggestion 1 and reproduction, a check before the question tool applies the skip rules to its question and options: In scope — A question card with the option "Skip local check once", or a question that offers the skip, with no skip word from the person, is refused; the same card after the person said skip, and a main-thread card with no skip offer, pass
- Issue #1005 suggestion 2, `skip`, `override` and `--no-verify` are skip words with near misses: In scope — A last message that offers to skip a check, to override a guard or to push with `--no-verify` is held at Stop, and ordinary uses of the words pass
- Issue #1005 suggestion 3 and comment point 3, the check runs only on the question tool and names the hosts it cannot see: In scope — The question hook is a separate PreToolUse entry for the question tool only
- Issue #1005 comment point 2, refuse the question tool from a subagent: In scope — A question card from a subagent is refused with "decide the reversible choice and report it to your coordinator."
- Issue #964, refuse at pre-push over 100 commits with the split steps, warn from 80, read the same number as ship: In scope — Pre-push refuses a branch with 101 commits over its base with the split steps of `commits_problem`, and keeps 80 commits as a warning
- Issue #964 near miss, a 79-commit branch gets neither: In scope — Pre-push passes a branch with 79 commits with no note
- Issue #964 comment, a `fold` command that joins commits by owner file (not done: a new command, far bigger than a fix): Later — coordinator — Authority: "Optional improvements + extra infra only on explicit request; never for robustness/best practice/future needs." (AGENTS.md)
- Issue #999 problem 1, the Stop hook judges a helper by plans it did not touch (not done: the hook holds no data that tells a helper branch from a builder that resumes its own Ready plan after its session base; both see the plan unchanged since that base): Later — coordinator — Authority: "Keep external or unsupported acceptance gaps explicit." (AGENTS.override.md)
- Issue #999 problem 2, the Stop hook blocks while the agent's own check holds the lock (not done: the lock holds no owner and each open resets its time; telling this session's check apart needs a new write in `check` or a transcript reader for each host): Later — coordinator — Authority: "Keep external or unsupported acceptance gaps explicit." (AGENTS.override.md)
- Issue #1066, a reviewer that took a task and did not hand in is blocked at Stop with the exact command: In scope — A reviewer session that took a task and did not hand in is blocked at Stop with the exact hand-in command and its review on standard input
- Issue #1066 tests, after the hand-in the session ends and a session with no task is not affected: In scope — After the hand-in, or with no task taken, the Stop hook does not block for the review

## Repository context

Owners: `.hooks/wait_text.py` (`LOOP`, `polls`); `.hooks/command_guard.py` (`decision`, the Bash and tool refusals); `.hooks/codex_rules.py` (the Codex prefixes); `.hooks/turn_rules.py` (`SKIPS`, the skip rule) and `.hooks/turn_text.py` (the Stop text scan); `.hooks/agent_hooks.py` (`CLAUDE_TOOL_HOOKS`); `.hooks/change_size.py` (`commit_note`, `commits_problem`) and `.hooks/push_text.py` (`commit_secrets_check`); `.hooks/challenge_host.py` (`task`, `answer`).
Same cause: #963: `LOOP` is the one loop pattern; `polls` is its one reader. #1005: the skip offer rule had one reader (`turn_problems`); the question hook reads the same rule through one function. #964: `commits_problem` (ship) and `commit_note` (check, pre-push) held the cap; pre-push now refuses through `commits_problem` with the count it already takes. #1117: `.hooks` had no kill, staging or comment-body handling (searched `pkill`, `killall`, `pgrep`, `git add`, `body=` in `.hooks`, `.agents`, `.claude`, `AGENTS.md`); shipped skills and rules hold none of the refused forms.
Single source: the cap and the warning line → `change_size.MAX_PR_COMMITS` and `WARN_PR_COMMITS`; the skip words → `turn_rules.SKIPS`; the hand-in command → `challenge_host.HAND_IN` form and `COMMAND`; the guard's refused prefixes → `command_guard` for Claude and Antigravity, `codex_rules` for Codex; the blanket `git add` flags → `command_guard.BLANKET_ADDS`, which `codex_rules` reads; the shell reading of the kill, staging and comment checks → `merge_guard.command_segments`.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11)
Hosts: the command guard runs in Claude Code and Antigravity; Codex reads only the exact prefixes in its rules file. The question hook runs only in Claude Code; Codex and Antigravity question tools are not seen. A delegated top-level thread has no subagent mark, so the subagent refusal reaches only subagents inside a session. The hand-in rule sees a reviewer whose project folder is the checkout that asked.

## Acceptance + steps

- [x] A foreground `for i in $(seq 1 50); do ...; sleep 10; done` is refused → `tests/test_polling.py::test_foreground_sleep_wait_is_denied`
- [x] A foreground `for` loop that waits with `perl -e 'select(undef,undef,undef,N)'` is refused → `tests/test_polling.py::test_foreground_sleep_wait_is_denied`
- [x] A `for` loop with no sleep, a short bounded retry, a sleeping `for` loop run in the background and a one-off perl `select` pass → `tests/test_polling.py::test_background_subagent_and_short_waits_pass`
- [x] `pkill`, `killall`, `kill $(pgrep ...)` and `pgrep ... | xargs kill` are refused with "killing by name can stop other agents' processes: stop the process you started, by its PID or session.", and `kill 1234`, `pgrep -f vite` and `grep pkill notes.md` pass → `tests/test_polling.py::test_killing_by_name_is_refused`
- [x] `git add -A`, `git add --all`, `git add .`, `git commit -a` and `git commit -am` are refused with "stage named paths: `git add <paths>`.", and `git add src/a.py`, `git add ./src/a.py` and `git commit --amend` pass → `tests/test_polling.py::test_blanket_staging_is_refused`
- [x] `gh api .../comments -f body="$(cat reply.md)"`, a `--raw-field body=` write, `gh pr comment --body` and `gh issue comment --body` are refused with "write the comment from a file: `--input <file>` or `-F body=@<file>`.", and `-F body=@file`, `--input file`, `--body-file` and a comment read pass → `tests/test_polling.py::test_inline_comment_bodies_are_refused`
- [x] The Codex rules file forbids the `pkill`, `killall`, `git add -A`, `git add --all`, `git add .` and `git commit -a` prefixes and its note names what a prefix cannot catch: `kill $(pgrep ...)`, a later blanket flag and inline comment bodies → `tests/test_hook_skip.py::test_codex_rules_forbid_kill_by_name_and_blanket_staging`
- [x] The installed subagent rule says "never end your turn while the run is going; wait for the host's end notice of a background run" → N/A — fixed on develop by 386705e35 (an ancestor of `origin/develop`), before this branch; that commit changed only `.claude/rules/subagents.md`, which `tests/test_updates.py` reads only as an installed file; no agent case is recorded for it
- [x] A question card with the option "Skip local check once", or a question that offers the skip, with no skip word from the person, is refused; the same card after the person said skip, and a main-thread card with no skip offer, pass → `tests/test_polling.py::test_a_question_card_that_offers_a_skip_is_refused`
- [x] A question card from a subagent is refused with "decide the reversible choice and report it to your coordinator." → `tests/test_polling.py::test_a_question_card_from_a_subagent_is_refused`
- [x] A last message that offers to skip a check, to override a guard or to push with `--no-verify` is held at Stop, and ordinary uses of the words pass → `tests/test_turn_text.py::test_skip_override_and_no_verify_offers_are_held`
- [x] The question hook is a separate PreToolUse entry for the question tool only → `tests/test_hook_setup.py::test_claude_hooks_add_the_question_tool_entry`
- [x] Pre-push refuses a branch with 101 commits over its base with the split steps of `commits_problem`, and keeps 80 commits as a warning → `tests/test_change_size.py::test_pre_push_refuses_a_branch_over_the_commit_cap`
- [x] Pre-push passes a branch with 79 commits with no note → `tests/test_change_size.py::test_pre_push_refuses_a_branch_over_the_commit_cap`
- [x] A reviewer session that took a task and did not hand in is blocked at Stop with the exact hand-in command and its review on standard input → `tests/test_challenge_host.py::test_a_reviewer_that_did_not_hand_in_is_held_at_stop`
- [x] After the hand-in, or with no task taken, the Stop hook does not block for the review → `tests/test_challenge_host.py::test_a_reviewer_that_did_not_hand_in_is_held_at_stop`

## Baseline + execution

Result: Passed
Evidence: `python3 .hooks/hard-eng.py check --base origin/develop --plan-stage Draft` on develop be5259211 with only this plan added: exit 0; 20 gates passed (format, lint, types, dead-code, duplicates, secrets and the rest); performance, tests and security are left to CI by the project's check policy. Repros on develop: `wait_text.polls` returns False for the `for ... seq 1 50 ... sleep 10` and perl `select` loops; `command_guard.decision` returns None for each kill, staging and comment form of #1117; `turn_rules.turn_problems` returns no problem for "I can skip the local push check once."
Execution: one builder in this worktree, issue by issue: a failing test commit, then the fix commit. Order: #963, #1117, #1005, #964, #1066. Review through `challenge` after the Complete check runs beside it.

## Risks + recovery

- The new guard refuses forms that agents in installed projects use today (`git add -A`, `pkill`); each refusal names the step that works. Recovery: revert the guard commit.
- Pre-push now refuses branches over 100 commits; a branch already over the cap must split before its next push. The message gives the split steps.

Review declined: .hooks/agent_hooks.py:837 .hooks/settings_merge.py:122 tests/test_challenge_host.py:624 a reviewer can end its turn on the second Stop without the hand-in :: every Stop rule, the gates included, lets the repeat Stop through by design so that a held agent cannot loop; the first hold names the exact hand-in command.

Review declined: .hooks/challenge_host.py:398 a reviewer that may write only to the review records leaves a taken request with no Stop mark :: with no mark the Stop hook does not hold it, which is the behavior before this branch; no supported host limits writes that way.

Review declined: .hooks/push_text.py:388 .agents/skills/he/references/requirements.md:134 a task branch off a long-lived branch other than the shipping base is counted from the shipping base at pre-push :: pre-push cannot see a PR's base, so it counts from `shipping.base` as `check` does; a branch off another long-lived branch is outside the flow Hard Eng supports, and the rule text now says what pre-push counts.

Review declined: .hooks/change_size.py:963 .hooks/push_text.py:379 a stale local base ref can raise the count :: the count uses the same base order as the `check` warning on develop; a stale local base also makes every other base-relative check stale, and the next fetch clears it.

Review declined: .hooks/command_guard.py:449 a `pgrep` substitution printed for context beside a `kill` of a recorded PID is refused :: a pgrep substitution and a kill in one shell call is rare outside kill by name; the refusal names the working step, and the two commands can run as separate calls.

Review declined: .hooks/turn_rules.py:54 an offered command whose `--no-verify` sits past 160 letters passes :: such a command with a pinned lease and a repeated full ref is far from real offers; the scan stays bounded to one sentence.

Review declined: .hooks/command_guard.py:384 .hooks/command_guard.py:386 `git add -A --chmod +x` and `git add -A -- :/` pass, and `git add -u --pathspec-from-file=paths.txt` is refused :: each form is rare in agent commands; reading every `git add` option and pathspec form needs Git's own parser, and the refusal names the form that works, `git add <paths>`.

Review declined: .hooks/turn_rules.py:67 a fenced command after a lead-in such as "I can run this now" passes Stop :: a fence is read as a quoted example, as the second round asked; telling an offered fence from an example needs the lead-in line, and an inline offer of the same command is held.

Review declined: .hooks/command_guard.py:451 .hooks/command_guard.py:452 .hooks/command_guard.py:454 `pgrep | head | xargs kill` and a second substitution after a first pass, and `pgrep ...; xargs kill < server.pids` is refused :: the shell reader gives segments without the pipe or list operator between them, so the check reads neighbours; each form is rare, `pkill`, `killall`, the direct substitution and the direct pipe are caught, and the refusal names the working step.

Review declined: .hooks/command_guard.py:429 .hooks/pr_create_check.py:32 `gh pr -R=owner/repo comment` passes :: the attached `-R=` form before the subcommand is rare; `-R owner/repo` and `--repo` there are read.

Review declined: .hooks/turn_rules.py:15 a period inside a name such as `Node.js` ends the sentence before an offered `or skip` :: the scan keeps to one sentence so that explanations pass; a direct offer such as "I can skip the check" is held.

Review declined: .hooks/turn_rules.py:57 "proceed without fixing the test by pushing with `--no-verify`" passes :: such a sentence is rare; the exclusion keeps "proceed without `--no-verify`" passing, and a direct offer of the flag is held.

Review declined: .hooks/wait_text.py:65 tests/test_polling.py:58 `seq 5 1` runs no rounds with GNU `seq` but counts as five :: the guard cannot know which `seq` the shell runs; counting down is the macOS result and the upper bound, and a loop that runs no rounds has no reason to be written.

Review declined: .hooks/wait_text.py:95 waits in branches that exclude each other are added :: the guard adds every wait in the loop body as an upper bound; telling exclusive branches apart needs a shell parser, and such a retry can run in the background.

Review declined: .hooks/turn_rules.py:404 .hooks/person_words.py:86 tests/test_hook_setup.py:766 an Antigravity Stop payload with no transcript lets a skip offer pass :: the four older skip words work the same way on develop; that payload holds no words of the person, so a held offer could not clear even when the person asked for the skip.

Review declined: .hooks/ship_actions.py:537 .hooks/ship_actions.py:599 tests/test_change_size.py:873 the local-check and saved-pass push paths do not refuse over the cap, and the test sets the push target itself :: both paths run or reuse a full `check` of the pushed commit, which warns over the cap, and `ship` refuses the same branch before merge; a count on those paths adds hook work to every push. The test sets the target as `push_checks` does on a follow-up push and passes the earlier tip as the base.

Review declined: .agents/skills/he/references/requirements.md:110 .agents/skills/he/references/requirements.md:134 features/guard-faults/PLAN.md:86 the Writing Great Skills Reader and the Claude and Codex judge cases did not run on the changed rule text :: the coordinator's brief for this builder starts no subagents; the Reader and both judge cases on the final text are left to the coordinator and listed as not checked.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Passed
Evidence: Red first, each new test run at its own failing-test commit in a scratch checkout: #963 4 of 44 polling cases failed; #1117 16 failed, 11 near misses passed; #1005 9 failed, 7 passed; #964 1 failed (exit 0 at 101 commits); #1066 1 failed (no block). Focused run after the rebase onto develop (17 test files, plus the update-runner hook case and the React Doctor command-input case): 1475 passed, 5 failed; the 5 were merge-guard near misses that wrote an inline comment body, which the guard now refuses on purpose; they now write the body from a file, and `tests/test_merge_refusal.py` reran with 518 passed. After the first review round, its 24 new cases failed first, then passed with the fixes; rebased onto develop, 11 focused files and the two named cases gave 1162 passed; the 14 test files on the shared `branch` fixture gave 289 passed, and the 6 Stop text files plus `test_stop_checks.py` and `test_stop_reuse.py` gave 559 passed. The second review round added 14 failing cases and the third 2; each failed first, then passed with its fix. The fifth round added 7 failing cases, each red first. After it and a rebase onto develop, the same 11 focused files and two named cases gave 1184 passed; ruff on the 18 changed Python files, the gate's `types` command (0 diagnostics) and `semgrep` with `performance.yaml` on the 9 changed hook files (0 findings) passed. Static: `uvx ruff@latest format --check` and `check` on the 16 changed Python files pass; `uvx pyrefly@1.5.2 check ...` gave 0 diagnostics, but the gate's own `types` command (`pyrefly@latest`) found 2 (an untyped empty dict in `challenge_host.unanswered`, an untyped payload in `command_guard.question_refusal`); both fixed, and that command now gives 0; `semgrep` with `performance.yaml` on the 9 changed hook files, 0 findings. Rule text: `requirements.md` is 35,963 bytes (Codex cuts at 36,000); `tests/test_skill_links.py`, `tests/test_requirements.py` and `tests/test_agent_doc_cases.py` passed (108). The guard gives the same refusals to an Antigravity `run_command` payload, and the hook work guard payload `git push origin HEAD` still passes with no new parse. Hook work (`uv run python hook_work.py --base origin/develop --case <one installed project>`) at 687ce6588 over develop 13d8a5f: pre-push, session and guard read "yes" on counts and on CPU; guard calls equal develop (4899); Stop gives no verdict (nothing to check) and makes 11 more calls, found with a per-function count: three for the three new skip words in the Stop word scan, the rest for the hand-in check and its one `os.access`. The hook work payload does not reach the new guard checks, so the guard was also timed on a `git add a.py && git commit` payload, 40 runs a side with compiled modules: 26.8 ms best on this branch against 27.1 ms on develop, after the bash reader was made to load only for a heredoc or a substitution (it cost about 1 ms before). The 37 other test files that call the changed functions gave 1553 passed at f0443ba5d. Review: six rounds; the sixth found only narrow points, declined above. Complete: `check --base origin/develop --plan-stage Complete` passed at 687ce6588, 19 gates, with tests, performance and security left to CI by the project's check policy. Not checked: the Writing Great Skills Reader and the Claude and Codex `agent_checks.py --judge` cases for the two changed requirement lines (no case reads HE-NO-FOREGROUND-POLL or HE-PR-COMMITS, and this builder starts no subagents); an agent case for the #993 line.
E2E: N/A — command guard, Stop hook and pre-push behavior; the focused tests run the real hook entries.
Real service: N/A — the hooks read local commands, transcripts and Git state; no outside service is called.
AI calls: N/A — no AI or paid-media call.
Retro: Escaped bugs from develop, each now caught by a test that failed there: the `for` poll (`tests/test_polling.py::test_foreground_sleep_wait_is_denied`), kill by name, blanket staging and inline comment bodies (`tests/test_polling.py`), skip offers in cards and with skip, override and `--no-verify` (`tests/test_polling.py`, `tests/test_turn_text.py`), the cap at pre-push (`tests/test_change_size.py::test_pre_push_refuses_a_branch_over_the_commit_cap`), the hand-in at Stop (`tests/test_challenge_host.py::test_a_reviewer_that_did_not_hand_in_is_held_at_stop`). Lessons: the mark that the Stop hook reads lives in Hard Eng's state folder, which setup ignores, so the review snapshot needs no exclusion and the test fixture ignores the folder as an installed project does; prove types with the gate's own command, not a pinned copy. No new prevention rule; the same-cause search found no other copy.

Delivery target: PR
Delivery: Pending — required remote proof.
