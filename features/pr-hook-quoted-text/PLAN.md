# The PR text hook reads only the shell text that can run

Status: Complete

## Outcome + scope

The PR text hook accepts a plain `gh pr create` or `gh pr edit` whose quoted title holds brackets, `#`, `;` or `&`, such as `--title "Fix the list (#881)"`. It looked for shell marks in the whole command, also inside quotes, so it refused that common title form. It still refuses a command that runs other shell text: marks or a comment outside quotes, and `$` or a backtick inside double quotes, also after a backslash. Non-goals: a change to the merge guard's own scan or to the PR text rules.

## Sources + coverage

Sources: N/A — found in this session on 2026-12-05, when the hook refused `gh pr create --title "Show no screens again in a release PR (#881)" --body-file <file>`; the maintainer's standing request of 2026-12-05 to fix all Hard Eng faults is the authority.
Deliverables: None

## Repository context

Owners: `.hooks/pr_create_check.py` `pr_write_problem` (the Bash form check of the PR text hook); `SHELL_MARKS` comes from `.hooks/merge_guard.py`.
Same cause: the scan ran `SHELL_MARKS` on the raw command text.
Single source: `SHELL_MARKS` stays the one list of shell marks; the hook now tests it only on the text that can run. `merge_guard.py` set the same list twice; the second copy is removed in its own commit.

## Decisions + authorization

Blockers: None
Decisions:
- Text inside single quotes never runs. Inside double quotes only `$` and a backtick can run, so the hook refuses only those two there.
- Inside double quotes bash drops the backslash before `$` or a backtick, but shlex keeps it, so the two would read different files. The hook refuses that form.
- A `#` at the start of a word outside quotes starts a comment in bash, but shlex reads the rest as arguments. The hook refuses it.
Authority: The maintainer's standing request of 2026-12-05 to fix all Hard Eng faults; commits, push and the rebase merge into `develop` are covered by the standing approval to merge task PRs when green.

## Acceptance + steps

- [x] A quoted title with brackets, `#`, `;` or `&`, and a `#` inside a word, pass the hook with a passing body file and are refused with a failing one → `tests/test_pr_create_check.py::test_a_failing_pr_body_is_refused_before_it_opens` (three new rows).
- [x] A title with `$(...)` or a backtick inside double quotes, a comment that hides `--body-file`, and an escaped `$` inside double quotes are refused → `tests/test_pr_create_check.py::test_a_pr_write_in_any_other_form_is_refused` (four new rows).
- [x] For each form the hook accepts, the hook reads the same arguments that real bash passes → `tests/test_pr_create_check.py::test_the_hook_reads_the_arguments_that_bash_passes`.

## Baseline + execution

Result: Passed
Evidence: Branch from `origin/develop` at e03da8887; develop CI passed on it.
Execution: Built in this thread; joins the next open-issues PR after its own review.

## Risks + recovery

An odd quote form that the scan reads wrongly could let a mark through; the hook still parses the command into one plain `gh pr` segment first (`command_segments`), which refuses chained commands. Recovery: revert the commit.

## ux_reference

N/A — no screen; the change is a hook rule.

## Verification

Result: Passed
Evidence: the title rows failed first with the shell text refusal; the comment row and the escaped `$` row failed on the first fix, then passed; `tests/test_pr_create_check.py`: 53 passed.
E2E: N/A — no user journey; the tests run the real hook on real commands.
Real service: N/A — no outside service.
Retro: the hook's scan read quoted text as shell text; a scan of a command checks only the text that can run, and a test compares the hook's reading with real bash.

Delivery target: Merge
Delivery: Pending — required remote proof.
