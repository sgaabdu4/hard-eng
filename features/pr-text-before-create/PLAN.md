# Check PR text before a PR opens

Status: Complete

## Outcome + scope

A PR body that breaks the PR text rules (Mermaid label lines over 13 characters, a missing `Undo:` or `Not checked:` line, too few diagrams, a wall of text) is refused before the PR opens or before its text changes, so no CI run fails on it and no edit and rerun follows. Non-goals: the UI evidence form, which needs the PR's changed files and stays with CI and `ship`; PRs opened through a tool that runs no Bash hook, which the rule text covers; Codex, whose rule file cannot run a check.

## Sources + coverage

Sources: the maintainer's message of 2026-12-05, read in full: "Every single PR that we have created, the PR text for Mermaid diagrams has failed. That's a bit of an issue and we are rerunning the test again. That does not make any sense. Hardened should be enforcing that at the very start anyway. Why were Mermaid diagrams created with this issue in the first place?"
Reviewer: None — one hook branch and one rule line; `challenge` reviews the change.
Deliverables: None

- PR text rules enforced at the start (maintainer): In scope — A failing body is refused before the PR opens
- No rerun of the text check (maintainer): In scope — The rule says to check the body file first
- No hook gets slower (standing): In scope — Other commands load no new module

## Repository context

Owners: `.hooks/polling.py` is the Claude Code and Antigravity Bash hook that already refuses a merge that skips `ship`; `.hooks/pr_text.py` owns the body rules (`body_problems`) that CI's `pr text`, `pr-text` and `ship` use; `.agents/skills/he-ship/references/checks.md` `PR text` says to run `pr-text --pr` only after a PR opens.
Same cause: every PR body is checked first by CI, after it exists.
Single source: the hook calls `pr_text.body_problems`; no rule is copied.

## Decisions + authorization

Blockers: None
Handoff: Approval
Decisions:
- The hook reads the body of `gh pr create` and `gh pr edit` from `--body-file`/`-F` (a file, not stdin) or `--body`/`-b`, and refuses it with every `body_problems` line. It skips a body it cannot read, a `--repo`/`-R` PR, and a `--base` that is not the shipping base, as CI's `pr text` skips that PR.
- Other commands pay one substring test; the parser and `pr_text` load only for a `gh pr create` or `gh pr edit`.
- The rule line says: check the body file with `pr-text --body-file <file> --base <base>` before a PR opens or its text changes.
Authority: The maintainer's words above: "Hardened should be enforcing that at the very start anyway." Commits, push and the rebase merge into `develop` are covered by the standing approval to merge task PRs when green; the release follows the release rule.

## Acceptance + steps

- [x] A failing body is refused before the PR opens → new `tests/test_pr_create_check.py::test_a_failing_pr_body_is_refused_before_it_opens`: `gh pr create` and `gh pr edit` with a body file or inline body holding a 14-character Mermaid label line are refused with the label problem; a passing body, a stdin body, a missing file, a `--repo` PR and another base pass.
- [x] The rule says to check the body file first → existing `tests/test_skill_links.py::test_documented_commands_and_flags_exist` passes with the edited `checks.md` line, so its `pr-text --body-file <file> --base <base>` command and flags exist.
- [x] Other commands load no new module → new `tests/test_pr_create_check.py::test_other_commands_load_no_pr_text_module`: a `git status` and a `gh pr view` through the hook leave `pr_text` and `pr_create_check` unloaded.

## Baseline + execution

Result: Passed
Evidence: Branch `fix/pr-text-before-create` from develop a6ba4bd55; develop CI (`Hard Eng`, `Canary`) passed on that commit.
Execution: Built in this thread; then `challenge`; then CI as the full check. One PR.

## Risks + recovery

A parse miss lets a bad body through → CI's `pr text` still refuses it. Recovery: revert the PR.

## ux_reference

N/A — no screen; the change is a command hook and one rule line.

## Verification

Result: Passed
Evidence: `tests/test_pr_create_check.py` was written first; its 6 refusal cases failed before the hook change and pass after it; a body the shell fills in (`--body "$(cat f)"`), a stdin body, a missing file, a `--repo` PR and another base pass. The tests that read the ship rules, the hook tests and `tests/test_gate_speed.py`: 826 passed. Static checks print `failed: none`; `hot-paths` 0 findings. `tests/test_merge_refusal.py` near-miss cases now assert no merge refusal, as their placeholder bodies fail the text rules; its module-load case drops `gh pr create`, which now loads the text rules on purpose.
E2E: N/A — no user journey; the tests run the hook on real command text.
Real service: N/A — no outside service; the hook reads a local file.
Retro: The first build judged a shell-filled inline body as literal text; the existing merge near-miss tests caught it, and the hook now skips a body the shell fills in.

Delivery target: Merge
Delivery: Pending — required remote proof.
