# Command guard and Stop hook faults: for-loop polls, kill by name, blanket staging, inline comment bodies, skip offers in question cards, the commit cap at pre-push and the review hand-in

Status: Ready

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
Single source: the cap and the warning line → `change_size.MAX_PR_COMMITS` and `WARN_PR_COMMITS`; the skip words → `turn_rules.SKIPS`; the hand-in command → `challenge_host.HAND_IN` form and `COMMAND`; the guard's refused prefixes → `command_guard` for Claude and Antigravity, `codex_rules` for Codex.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11)
Hosts: the command guard runs in Claude Code and Antigravity; Codex reads only the exact prefixes in its rules file. The question hook runs only in Claude Code; Codex and Antigravity question tools are not seen. A delegated top-level thread has no subagent mark, so the subagent refusal reaches only subagents inside a session. The hand-in rule sees a reviewer whose project folder is the checkout that asked.

## Acceptance + steps

- [ ] A foreground `for i in $(seq 1 50); do ...; sleep 10; done` is refused → `tests/test_polling.py::test_foreground_sleep_wait_is_denied`
- [ ] A foreground `for` loop that waits with `perl -e 'select(undef,undef,undef,N)'` is refused → `tests/test_polling.py::test_foreground_sleep_wait_is_denied`
- [ ] A `for` loop with no sleep, a short bounded retry, a sleeping `for` loop run in the background and a one-off perl `select` pass → `tests/test_polling.py::test_background_subagent_and_short_waits_pass`
- [ ] `pkill`, `killall`, `kill $(pgrep ...)` and `pgrep ... | xargs kill` are refused with "killing by name can stop other agents' processes: stop the process you started, by its PID or session.", and `kill 1234`, `pgrep -f vite` and `grep pkill notes.md` pass → `tests/test_polling.py::test_killing_by_name_is_refused`
- [ ] `git add -A`, `git add --all`, `git add .`, `git commit -a` and `git commit -am` are refused with "stage named paths: `git add <paths>`.", and `git add src/a.py`, `git add ./src/a.py` and `git commit --amend` pass → `tests/test_polling.py::test_blanket_staging_is_refused`
- [ ] `gh api .../comments -f body="$(cat reply.md)"`, a `--raw-field body=` write, `gh pr comment --body` and `gh issue comment --body` are refused with "write the comment from a file: `--input <file>` or `-F body=@<file>`.", and `-F body=@file`, `--input file`, `--body-file` and a comment read pass → `tests/test_polling.py::test_inline_comment_bodies_are_refused`
- [ ] The Codex rules file forbids the `pkill`, `killall`, `git add -A`, `git add --all`, `git add .` and `git commit -a` prefixes and its note names what a prefix cannot catch: `kill $(pgrep ...)`, a later blanket flag and inline comment bodies → `tests/test_hook_skip.py::test_codex_rules_forbid_kill_by_name_and_blanket_staging`
- [ ] The installed subagent rule says "never end your turn while the run is going; wait for the host's end notice of a background run" → N/A — fixed on develop by 386705e35 (an ancestor of `origin/develop`), before this branch; that commit changed only `.claude/rules/subagents.md`, which `tests/test_updates.py` reads only as an installed file; no agent case is recorded for it
- [ ] A question card with the option "Skip local check once", or a question that offers the skip, with no skip word from the person, is refused; the same card after the person said skip, and a main-thread card with no skip offer, pass → `tests/test_polling.py::test_a_question_card_that_offers_a_skip_is_refused`
- [ ] A question card from a subagent is refused with "decide the reversible choice and report it to your coordinator." → `tests/test_polling.py::test_a_question_card_from_a_subagent_is_refused`
- [ ] A last message that offers to skip a check, to override a guard or to push with `--no-verify` is held at Stop, and ordinary uses of the words pass → `tests/test_turn_text.py::test_skip_override_and_no_verify_offers_are_held`
- [ ] The question hook is a separate PreToolUse entry for the question tool only → `tests/test_hook_setup.py::test_claude_hooks_add_the_question_tool_entry`
- [ ] Pre-push refuses a branch with 101 commits over its base with the split steps of `commits_problem`, and keeps 80 commits as a warning → `tests/test_change_size.py::test_pre_push_refuses_a_branch_over_the_commit_cap`
- [ ] Pre-push passes a branch with 79 commits with no note → `tests/test_change_size.py::test_pre_push_refuses_a_branch_over_the_commit_cap`
- [ ] A reviewer session that took a task and did not hand in is blocked at Stop with the exact hand-in command and its review on standard input → `tests/test_challenge_host.py::test_a_reviewer_that_did_not_hand_in_is_held_at_stop`
- [ ] After the hand-in, or with no task taken, the Stop hook does not block for the review → `tests/test_challenge_host.py::test_a_reviewer_that_did_not_hand_in_is_held_at_stop`
- [ ] Logic: hook work stays at base for the guard, Stop, session and pre-push entries → N/A — no test can time a hook against its base; `hook_work.py --base origin/develop` on one installed project measures it, and each verdict line must read yes

## Baseline + execution

Result: Passed
Evidence: `python3 .hooks/hard-eng.py check --base origin/develop --plan-stage Draft` on develop be5259211 with only this plan added: exit 0; 20 gates passed (format, lint, types, dead-code, duplicates, secrets and the rest); performance, tests and security are left to CI by the project's check policy. Repros on develop: `wait_text.polls` returns False for the `for ... seq 1 50 ... sleep 10` and perl `select` loops; `command_guard.decision` returns None for each kill, staging and comment form of #1117; `turn_rules.turn_problems` returns no problem for "I can skip the local push check once."
Execution: one builder in this worktree, issue by issue: a failing test commit, then the fix commit. Order: #963, #1117, #1005, #964, #1066. Review through `challenge` after the Complete check runs beside it.

## Risks + recovery

- The new guard refuses forms that agents in installed projects use today (`git add -A`, `pkill`); each refusal names the step that works. Recovery: revert the guard commit.
- Pre-push now refuses branches over 100 commits; a branch already over the cap must split before its next push. The message gives the split steps.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Pending
Evidence: Pending
E2E: N/A — command guard, Stop hook and pre-push behavior; the focused tests run the real hook entries.
Real service: N/A — the hooks read local commands, transcripts and Git state; no outside service is called.
AI calls: N/A — no AI or paid-media call.
Retro: Pending

Delivery target: PR
Delivery: Pending — required remote proof.
