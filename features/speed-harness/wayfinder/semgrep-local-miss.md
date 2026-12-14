# Local Semgrep reuse miss

Type: research
Status: open
Assignee: none
Blocked by: none

## Question

Per-file Semgrep reuse exists, and CI's `hard-eng-checks` median is 66 s. Why did a local `check --static --gate ./security` in a fresh worktree pass no `--exclude` and rescan all 3,542 files? Candidates: the rule key changed (tool identity, a rule file, an ignore file), `semgrep_plan` returned no plan (`reads_unlisted`, settings, tool), or no record matched the files. The answer decides slice 7.
