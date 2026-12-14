# Local Semgrep reuse miss

Type: research
Status: open
Assignee: none
Blocked by: none

## Question

Per-file Semgrep reuse exists, and CI's `hard-eng-checks` median is 66 s. Why did a local `check --static --gate ./security` in a new worktree pass no `--exclude` and rescan all 3,542 files? The worktree reads the shared store in the Git common folder, which held an 868-file record written at 09:14 the same day, so a cold store is probably not the cause. Candidates: the rule key changed (tool identity, a rule file, an ignore file), `semgrep_plan` returned no plan (`reads_unlisted`, settings, tool), or no record matched the files. The answer decides slice 7.

## Resolution so far

Reproduced on develop `774782127` (repair builder, 14 Dec 2026): 1,088 s, all 834 targets scanned, no store entry for the rules key; the store holds 83 keys with several new each day. The rules key changes between runs, so the per-file records never match. The [semgrep-reuse-repair plan](../../semgrep-reuse-repair/PLAN.md) finds which key input changes and fixes it.
