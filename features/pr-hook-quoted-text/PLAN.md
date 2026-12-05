# The PR text hook reads only the shell text that can run

Status: Complete

## Outcome + scope

The PR text hook accepts a plain `gh pr create` or `gh pr edit` whose quoted title holds brackets, `#`, `;` or `&`, such as `--title "Fix the list (#881)"`. It looked for shell marks in the whole command, also inside quotes, so it refused that common title form. It still refuses any form that bash and the hook's reader can read apart: shell marks or `#` outside quotes, `$` or a backtick inside double quotes, and any backslash but a line end outside quotes. It reads a flag's value as gh does, so a title that starts with `-R` or `-b` is a title. Non-goals: a change to the merge guard's own scan or to the PR text rules.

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
- Backslashes: bash and shlex treat a backslash in quotes and before most letters differently, so the hook refuses every backslash but a line end outside quotes, which it removes as bash does. A title with a space is quoted instead.
- `#`: shlex starts a comment inside a word and bash does not. To find which command writes a PR, the hook reads the words as bash splits them: a comment is dropped, and a `#` inside a word stays a letter. A PR write that holds any `#` outside quotes is then refused. A command with only a comment and no PR body write passes as before, and a `--dry-run` that is only in a comment exempts nothing. A `--dry-run` exempts only a plain command that passes the shell text check, so a misread quote or comment can never exempt a write. A dry run chained to another command, or with `$(...)` in its text, which the base exempted, is now refused; run it alone and pass the body with `--body-file`, not `$(...)`. The base let a `$(...)` in a dry-run body run a hidden `gh pr edit` with a failing body; a merge guard test row that used `$(cat b.md)` in a dry run is removed, since a row with a merge title and `--body-file` already covers that path. Older forms that shlex reads unlike bash (an ANSI-C quote, heredoc text, a comment joined by a line-end backslash) are issue #890.
- Flag values: a gh flag that is not a switch takes the next word whole, so the hook looks for `--repo` and the body flags only where gh reads a flag.
- Review declined: .hooks/pr_create_check.py:108 an escaped space such as `Fix\ #881` is now refused although the base allowed it :: the hook refuses every backslash on purpose, because the base read other backslash forms unlike bash; the refusal names the plain form, and a quoted title passes.
- Review declined: .hooks/pr_create_check.py:140 a label-only edit whose line-end backslash joins a comment line with an apostrophe is refused :: it sets no body, so the refusal is on the safe side and names the plain form; the reader fix for line joins is issue #890.
Authority: The maintainer's standing request of 2026-12-05 to fix all Hard Eng faults; commits, push and the rebase merge into `develop` are covered by the standing approval to merge task PRs when green.

## Acceptance + steps

- [x] A quoted title with brackets, `#`, `;` or `&`, or one that starts with `-R` or `-b`, in a create or an edit, passes with no refusal at all for a passing body file and is refused by the PR text rules for a failing one, and real bash passes that same body file → `tests/test_pr_create_check.py::test_a_quoted_title_is_checked_on_the_body_file_that_bash_passes` (4 forms, 8 cases; all 8 agree with bash).
- [x] `$(...)` or a backtick in double quotes, a comment that hides `--body-file`, an escaped `$`, a backslash in quotes, an unquoted `#` in an edit title and an escaped space are refused → `tests/test_pr_create_check.py::test_a_pr_write_in_any_other_form_is_refused` (seven new rows).
- [x] The hook takes the same body file that real `gh` opens: with a body file that does not exist, `gh` names the file it tried to open, offline, with a dummy token → `tests/test_pr_create_check.py::test_the_hook_reads_the_body_file_that_gh_opens` (5 inputs, titles that start with `-R` or `-b`, a switch, short flags and `--body-file=`; all 5 agree).
- [x] A label-only `gh pr edit` with a trailing comment that holds an apostrophe passes, and a `--dry-run` only in a comment does not exempt a write → `tests/test_pr_create_check.py::test_a_command_that_sets_no_body_here_passes` and `tests/test_pr_create_check.py::test_a_form_that_shlex_reads_unlike_bash_is_refused` (one new row each).
- [x] Each refused backslash, comment or in-word `#` form is one that real bash reads unlike one of the hook's two shlex readings (with and without comments) → `tests/test_pr_create_check.py::test_a_form_that_shlex_reads_unlike_bash_is_refused` (5 inputs; all 5 differ), and the hook refuses each of them.
- [x] The hook never passes a command where real bash runs a PR body write: a heredoc body with a `#` line and an apostrophe, `$#`, `#` in a file name after `>`, a trailing `# --dry-run`, a `# --dry-run` line joined by a line-end backslash, an ANSI-C quoted title before `# ' --dry-run`, a title whose value is `--dry-run` and an in-word `#` in a title → `tests/test_pr_create_check.py::test_the_hook_refuses_each_command_where_bash_runs_a_pr_body_write` (8 rows, each run by bash with a gh function that records its calls; each row asserts that bash writes). A comment after `;` passes, and a joined comment line on a label-only edit is refused on purpose (one new row each).

## Baseline + execution

Result: Passed
Evidence: Branch from `origin/develop` at e03da8887; develop CI passed on it.
Execution: Built in this thread; joins the next open-issues PR after its own review.

## Risks + recovery

A gh switch missing from `SWITCHES` takes the next word as its value, so the hook finds no body file and refuses; that errs toward a refusal. The hook still parses the command into one plain `gh pr` segment first (`command_segments`), which refuses chained commands. Recovery: revert the commit.

## ux_reference

N/A — no screen; the change is a hook rule.

## Verification

Result: Passed
Evidence: the quoted title rows failed first on the base with the shell text refusal; the `-R` and `-b` title rows, the edit `#` row, the backslash rows and the escaped space row failed on the first fix (5 failed), then passed; the joined `# --dry-run` row passed the hook before a `--dry-run` needed the plain form (a side-by-side run of develop and the branch found it), and the ANSI-C row passed on both, then both were refused; `tests/test_pr_create_check.py`: 77 passed, in parallel and serial, on the final revision of this slice.
E2E: N/A — no user journey; the tests run the real hook on real commands.
Real service: N/A — no outside service.
Speed: a command with no quote, backslash or `#` takes the old single regex search. `pr_write_problem` on three plain PR commands, 300 alternating runs, two times: develop 299 µs and 306 µs median, branch 293 µs and 298 µs; after the comment fix (a command with no `#` skips the bash view), develop 184 µs and 223 µs, branch 182 µs and 219 µs. After the `--dry-run` flag fix and the bash table: develop 177 µs and 178 µs median, branch 178 µs and 178 µs. After a `--dry-run` needed the plain form: develop 179 µs and 173 µs median, branch 179 µs and 172 µs. Semgrep 1.187.0 `performance.yaml` on `pr_create_check.py` and `merge_guard.py`: no findings.
Retro: the hook's scan read quoted text as shell text; a scan of a command checks only the text that can run, and a test compares the hook's reading with real bash.

Delivery target: Merge
Delivery: Pending — required remote proof.
