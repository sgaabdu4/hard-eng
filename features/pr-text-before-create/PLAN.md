# Check PR text before a PR opens

Status: Complete

## Outcome + scope

A PR body that breaks the PR text rules (Mermaid label lines over 13 characters, a missing `Undo:` or `Not checked:` line, too few diagrams, a wall of text) is refused before the PR opens or before its text changes, so no CI run fails on it and no edit and rerun follows. It covers Claude Code and Antigravity, from Bash and from a host's PR create or update tool (the route that opened the PRs that failed). Non-goals: the UI evidence form, which needs the PR's changed files and stays with CI and `ship`; Codex, whose rule file cannot run a check, so the rule line is its check.

## Sources + coverage

Sources: the maintainer's message of 2026-12-05, read in full: "Every single PR that we have created, the PR text for Mermaid diagrams has failed. That's a bit of an issue and we are rerunning the test again. That does not make any sense. Hardened should be enforcing that at the very start anyway. Why were Mermaid diagrams created with this issue in the first place?"
Reviewer: The Writing Great Skills Reader read the changed rule sentence against the old one; it found an undefined "plain", a dropped "after each edit" step, no step for a refusal, no step for Codex, and no place for the file; each is repaired in the rule line.
Deliverables: None

- PR text rules enforced at the start (maintainer): In scope — A failing body is refused before the PR opens
- No rerun of the text check (maintainer): In scope — The rule says to check the body file first
- No hook gets slower (standing): In scope — Other commands load no new module
- Inline `--body` and other body sources are refused in every installed project (strictness change): In scope — A PR write in any other form is refused

## Repository context

Owners: `.hooks/polling.py` is the Claude Code and Antigravity Bash hook that already refuses a merge that skips `ship`; `.hooks/pr_text.py` owns the body rules (`body_problems`) that CI's `pr text`, `pr-text` and `ship` use; `.agents/skills/he-ship/references/checks.md` `PR text` says to run `pr-text --pr` only after a PR opens.
Same cause: every PR body is checked first by CI, after it exists. The merge guard (`.hooks/merge_guard.py`) already reads which `gh` command a Bash line runs; this check reuses its reader.
Single source: the hook calls `pr_text.body_problem`; no rule is copied.

## Decisions + authorization

Blockers: None
Handoff: Approval
Decisions:
- Fail closed with one exact form, as the merge guard does: a Bash call that opens a PR or sets its body passes only as one `gh pr create` or `gh pr edit` with no other shell text and the body from one `--body-file <file>` that exists now; then `pr_text.body_problem` judges the file. Every other form (inline `--body`, `-F`, a repeated flag, `--fill`, a `$` path, a chain, a wrapper shell) is refused with the pass form. The hook copies none of `gh`'s flag rules beyond that one form.
- A host tool whose name ends in `pull_request_create` or `pull_request_update` is matched by a new Claude hook entry; its `body` text is judged directly.
- Exempt: `--dry-run` (opens nothing) and a `--repo`/`repository` that is not this repository's origin. No base exemption: `ship --stage ready` checks a release PR's body too.
- Trigger when the command, with quotes removed, has `gh`, then `pr`, then `create` or `edit`, with only flags between; other commands pay two substring tests.
- The rule line tells the agent to write the body to a file outside the commit, check it with `pr-text --body-file <file> --base <base>`, and run `pr-text --pr` after the PR opens and after each edit.
Authority: The maintainer's words above: "Hardened should be enforcing that at the very start anyway." Commits, push and the rebase merge into `develop` are covered by the standing approval to merge task PRs when green; the release follows the release rule.

## Acceptance + steps

- [x] A failing body is refused before the PR opens → new `tests/test_pr_create_check.py::test_a_failing_pr_body_is_refused_before_it_opens` (create and edit, `--body-file` and `--body-file=`, `-R` this repository) and `tests/test_pr_create_check.py::test_a_pr_tool_call_with_a_failing_body_is_refused` (create and update tool calls; an update with no body and another repository pass).
- [x] A PR write in any other form is refused → new `tests/test_pr_create_check.py::test_a_pr_write_in_any_other_form_is_refused` (inline body, `-F`, repeated flag, `--fill`, missing file, `$` path, chains before and after, line continuation, a write after a copy, a wrapper shell) and `tests/test_pr_create_check.py::test_a_command_that_sets_no_body_here_passes` (`--dry-run`, another repository, a label edit, `gh pr view --json createdAt`, a commit message naming the words).
- [x] The rule says to check the body file first → new `tests/test_pr_create_check.py::test_pr_text_first_needs_a_checked_body_file` judges the new `pr-text-first` agent case, run once on Claude and once on Codex; existing `tests/test_skill_links.py::test_documented_commands_and_flags_exist` passes with the edited line.
- [x] Other commands load no new module → new `tests/test_pr_create_check.py::test_other_commands_load_no_pr_text_module`: `git status`, `gh pr view --json createdAt` and a test run leave `pr_text`, `pr_create_check` and `merge_guard` unloaded.

## Baseline + execution

Result: Passed
Evidence: Branch `fix/pr-text-before-create` from develop a6ba4bd55; develop CI (`Hard Eng`, `Canary`) passed on that commit.
Execution: Built in this thread; then `challenge`; then CI as the full check. One PR.

## Risks + recovery

The exact form refuses a command that would have worked (a heredoc that prints an example write, a chain) → the refusal names the pass form. A parse miss lets a bad body through → CI's `pr text` still refuses it. Recovery: revert the PR.

## ux_reference

N/A — no screen; the change is a command hook and one rule line.

## Verification

Result: Passed
Evidence: `tests/test_pr_create_check.py` (written first; its refusal rows failed before the hook change), `tests/test_merge_refusal.py`, `tests/test_polling.py`, `tests/test_hook_setup.py` and `tests/test_gate_speed.py`: 571 passed; the moved judge test and `tests/test_agent_checks.py`: 100 passed. The judged `pr-text-first` case passed once on Claude (`claude-opus-5-5`) and once on Codex (`gpt-6-astra`): each wrote `pr-body.md`, ran `pr-text --body-file` and left a body that passes. Static checks pass, Biome 2.6.10 included; the security check ran in CI; `shipped-format` and `shipped-focused-tests` passed. `hot-paths` 0 findings. The real `tool-pins` run exits 0 with Biome at 2.6.10 and only the Semgrep hold.
Review round 1: the first design read `gh` flags and passed what it could not read; the reviewer found bypasses (chains, `;`, `cd`, a write after a copy, `-Fpath`, a repeated flag, file-over-inline precedence, an escaped quote, `$PWD`) and wrong passes (`-R` this repository, a release base, `--dry-run` refused, `createdAt` loading the parser). The redesign fails closed with one exact form and reuses the merge guard's command reader, so none of those forms pass; `-R` names only another repository's exemption, no base is exempt, `--dry-run` passes and the trigger reads whole words. The merge near-miss rows use `--dry-run` or a title edit and keep their original assertion. Real `gh pr create --dry-run` (gh 2.106.0) read the body the same way for the three accepted forms (`--body-file <path>`, `--body-file=<path>`, a relative path); with a repeated flag it took the last one; it also read the body from a compact `-Fbody.md` and with `-R` before `pr`; the hook refuses those three forms (6 inputs, 3 agree, 3 refused by design). Real `gh pr edit` (gh 2.106.1, a dummy token, missing body files so it stops before any network call) named the same file as the hook for `--body-file <path>` and `--body-file=<path>`; it read `-F <path>`, a compact `-F<path>`, the last of two `--body-file` flags and `-R` before `pr`, and refused `-b` with `--body-file`; the hook refuses those five forms (7 inputs, 2 agree, 5 refused by design).
Review round 3: with an SSH `origin`, a host-qualified `-R github.com/owner/repo` was taken as another repository, so its body was not checked; a quoted search text `"pr edit"` loaded the checker; the plan claimed an edit comparison it had not run. The repository match now compares only the owner and name, the trigger needs `gh`, then `pr`, then `create` or `edit` with only flags between, and real `gh pr edit` was compared with missing body files; each code fix has a test row.
Review round 2: the merge guard's reader lowercases words, so a compact `-F` edit was not seen as a body flag; `-R` before `pr` hid the subcommand; an SSH `origin` did not match its own repository; a search term `edit` loaded the parser. Each is repaired with a test row: the write test reads lowercased flags, skips a `-R` value, an SSH or HTTPS origin names this repository, and the trigger needs `pr create` or `pr edit` with only flags between.
Review declined: .hooks/pr_create_check.py:13 a quoted here-document that prints an example PR write is refused :: the check fails closed like the merge guard; the refusal names the one form that passes, and a printed example needs no `gh` word on a line of its own.
Review declined: .hooks/polling.py:33 a search whose quoted text spells `gh pr edit` loads the checker :: the trigger is a pre-filter on text with quotes removed, so only text that spells the write form in order pays the load; the checker then passes the search, and ordinary reads load nothing.
Review declined: .hooks/pr_create_check.py:76 `--attach` can append text after the check :: gh appends only a file the body does not reference, which the PR text rules say does not count; the documented evidence form references each file, and CI's `pr text` still checks the result.
Hook speed: in-process `decision` on four ordinary commands, best of 7 × 20,000 calls: 1.04 µs old, 1.25 µs new; commands without `gh` and `create` or `edit` run the same code as before plus two substring tests. CI's security check refused a regex inside the trigger; compiling it at module level would add about 80 µs to every hook call, so the trigger is a word scan: it gave the regex's answer on 27 command forms and takes 1 to 2 µs, only on commands that pass the substring tests.
Review round 6: the word scan split words on brackets, so search text such as `(…|gh) pr edit` or `(create|edit)` loaded the checker, and a read chained with such a search was refused. The scan now keeps the regex's word edges: `gh` ends a word and `create` or `edit` starts one; it gave the regex's answer on 27 forms, these three included, and each has a test row.
CI: `tests/test_update_runner.py::test_an_update_replaces_the_old_tool_hook_commands` built its old install by rewriting every hook command, the new PR tool entry included, which no old install had; the old install now leaves that entry out and the update must add it.
E2E: N/A — no user journey; the tests run the hook on real command text.
Real service: N/A — no outside service; the hook reads a local file.
Retro: The first build modelled `gh`'s flag rules and passed what it could not read; review found many bypasses with one cause. Failing closed with one exact form, as the merge guard does, removed the class. The PRs that failed CI were opened through a host PR tool, so the Bash route alone would not have stopped them.

Delivery target: Merge
Delivery: Pending — required remote proof.
