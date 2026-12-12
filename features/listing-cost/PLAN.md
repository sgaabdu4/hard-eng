# Installed files add no per-file work to the pre-push and session hooks

Status: Complete

## Outcome + scope

Each file that Hard Eng installs into a project adds no hook work beyond the noise band, and no gate result changes. An install's listing leaves out `.hooks/`, which update replaces whole, and the skill folders that its source file names; a project's own skills, other `.agents/` files and `.claude/` stay. Hard Eng's own tree, which has no source file, lists as before. Non-goals: the hook_work verdict rule, the branches that add new installed files.
Journeys: N/A — hook internals; no user screen or message changes.

## Sources + coverage

Sources: N/A — the coordinator's brief in this session is the only source; its later decisions are in Authority.

## Repository context

Owners: `.hooks/project_files.py` (`project_names`, `SOURCE_FILE`), `.hooks/gate_config.py` (`regular_files`, `load_groups`), `.hooks/scope_check.py` (`installed_files`), `.hooks/python_dead_code.py` (`_tracked_python_files`, `_manifest_child_prefixes`), `hook_work.py` (clone setup).
Same cause: a profile that counts calls for each function and tags each with its nearest hook line, on an installed project, with one dummy `.hooks` module and one dummy skill reference:
- No source file (how hook_work built its clones): pre-push +138 calls. `gate_config.regular_files` +56 (a `Path` for each name, turned back into text for `lstat`); `_tracked_python_files` +62 (two `Path` stats for each `.py` name that `package_python_files` then drops); the `rglob("pyproject.toml")` walk, which enters `.git`, `node_modules` and `.venv`; small rest.
- With the case's source file (how real installs run): +150 calls, of which `scope_check.installed_files` +110 (`Path` plus `relative_to` is about 110 calls for each of about 332 `.hooks` entries).
- The same `installed_files` lead in the brief was right for real installs; hook_work did not reach it, as its clones replaced `.hooks` and lost the source file.
Single source: the source-file path had two copies (`gate_config.SOURCE_FILE`, `scope_check.MARKER`); both now read `project_files.SOURCE_FILE`. `hook_work.SOURCE_MARKER` stays, as `hook_work.py` is not an installed hook. The installed folders have one reader, `project_files.installed_paths` (moved from `hot_paths`), which the listing, Semgrep, the hot-path rules and the skill-size rule all use. `UNOWNED` and `SOURCE_FOLDERS` are only read.

Decision: hook_work gives each side an empty file at each installed path (under `.hooks/` and `.agents/skills/`) that only the other side holds, and the verdict stays exact, counts head <= base, with no allowance number. Reason: after this change the real floor for two added installed files is +9 pre-push calls with noise 0 (under the profiler: Python's import cache 3, the `.hooks` walk 3, the listing parse 4, the filter 2); the import-cache part comes from a case-insensitive file system and may differ on Linux, so a fixed allowance would be wrong somewhere, while a rise in the cost for each file still shows across all installed files on both sides — the user, "any ms increase in any hook is a violation" (2026-10-30), and "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (2026-11-11), applied by the coordinator, 2026-12-12

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the coordinator's brief: "Fix the root cause with the smallest change" and "Do not change which files any caller gets". Its later decision widened the limit: "Your limit relaxes from 'do not change which files a caller gets' to 'no gate result changes'", and "In a project with .hooks/hard-eng-source.json, gate_config.regular_files leaves out the installed folders" and "hook_work: measure pre-push, guard and stop on the marker path".
Proposal — `.claude/`, a project's own skills and other `.agents/` files stay in the listing: projects keep hook scripts, settings and skills of their own there; a fixture showed that dropping `.claude/` changes three results, and the review showed that dropping all of `.agents/` hides a project skill's scripts from ShellCheck and the file-length rule; yes — coordinator, "If one caller really needs an installed file, keep that caller's read and say which one."

## Acceptance + steps

- [x] Logic: `regular_files` stats each name as text and builds a `Path` only for a kept name → `tests/test_gate_speed.py::test_the_file_list_holds_only_regular_files`
- [x] Logic: an install's own file list leaves out `.hooks/` and the skills its source file names, and keeps a project's own skill, other `.agents/` files and `.claude/`; Hard Eng's own tree, without the source file, keeps all; given names are kept as given → `tests/test_line_counts.py::test_an_install_lists_no_hooks_or_installed_skill_file`
- [x] Logic: the Appwrite retirement scan and the decision-scope check keep the full listing, as a decision can name an installed path → N/A — same output; `retire_appwrite_cli` and `validate_decisions` pass `listed_names(root)`, which `regular_files` keeps as given
- [x] Logic: no caller result changes: 195 outputs equal before and after (config load, config load at session start, manifests, workflows, language label, screen stacks, project files, services, Marionette, JavaScript files, Swift projects, UI library, source roots) on 13 installed projects, Hard Eng's own tree and a fixture with a project skill → N/A — a scratch comparison of the old and new code, not a test
- [x] Logic: the dead-code Python listing gets the same files; git leaves out the three folders that `package_python_files` dropped before → `tests/test_python_dead_code.py::test_vulture_gate_allows_valid_confidence_entry_points_decorators_and_exempt_excludes`
- [x] Logic: the child-package search finds the same folders; it checks the installed folders' own manifests at the top and never lists their entries, nor enters the folders whose finds it drops → `tests/test_python_dead_code.py::test_vulture_gate_allows_valid_confidence_entry_points_decorators_and_exempt_excludes`
- [x] Logic: `installed_files` lists `.hooks` with `scandir` and gives the same names → N/A — equal on 13 installed projects and a fixture (hidden files, `__pycache__`, a file link, a folder link, a broken link, an unreadable folder, a pipe)
- [x] Logic: hook_work runs pre-push, guard and stop with the case's source file and only the skills that file names, as setup installs them; session runs without it and keeps every skill → `tests/test_hook_work.py::test_a_pre_push_clone_keeps_the_source_marker_of_the_case`
- [x] Logic: for pre-push, guard and stop, hook_work gives each tree an empty file at each installed path that only the other holds, and none outside the installed folders; session keeps the trees as they are, as its listing still holds the installed folders → `tests/test_hook_work.py::test_each_tree_gets_an_empty_file_for_an_installed_path_only_the_other_holds`
- [x] Logic: a skill folder that became a link on one side gets no empty file, and the link stays as it is → `tests/test_hook_work.py::test_a_skill_folder_that_became_a_link_gets_no_empty_file`
- [x] Logic: hook_work fills each submodule skill from the source's own checkout, as setup installs it, so a measured pre-push passes the skill links instead of stopping at "Unresolved skill link" → `tests/test_hook_work.py::test_a_submodule_skill_is_filled_from_the_source_checkout`
- [x] Logic: the push check takes its narrow options from `ci_jobs.py` alone when that file holds both, so a push opens two files fewer, which offsets the source-file read that the install listing adds; an older revision still reads its runner → `tests/test_push_text_checks.py::test_a_current_revision_reads_its_push_options_from_ci_jobs_alone`
- [x] Logic: two added installed files cost +9 pre-push calls with the source file kept, the floor named in the Decision; with equal installed path sets, hook_work reports 0 → N/A — a measure; numbers in Verification
- [x] Logic: the widest-run test holds each gate of the scheduler's first batch until the whole batch runs, then counts the gates that ran at once, so CI load cannot lower the count, and a scheduler that starts too many or a pool too small to run them still fails; the two #1198 commits come unchanged from the guard branch, as this branch's CI shard failed that test twice, and a third commit adds the hold after review → `tests/test_gate_memory.py::test_gates_with_no_record_run_as_many_at_once_as_the_old_budget_allowed`

## Baseline + execution

Result: Passed
Evidence: hook_work, origin/develop against origin/develop plus the two dummy files, on an installed project, clones without the source file: pre-push +145 calls (noise 47), session +169 (noise 122), both "counts head <= base: no". Profile with the source file, before the `installed_files` fix: pre-push +150.
Execution: One builder, this session; reviews through `challenge`.
Review declined: .hooks/scope_check.py:102 .hooks/update.py:275 Deptry's default exclusion rebuilds the skill inventory for each skill file :: measured, not reached on the case: calls in `update.py` are 3,590 with and without the dummy skill reference, and pre-push stays inside the noise band
Review declined: .hooks/gate_config.py:952 .hooks/gate_config.py:191 git returns installed paths before the filter :: about 2 calls for each installed file in the listing parser; the measured pre-push difference for two files is inside the noise band, and a pathspec in `listed_with_blobs` would change the listing that the derived-copy proof shares
Review declined: hook_work.py:407 features/listing-cost/PLAN.md:40 session runs without the source file :: the coordinator decided "Session keeps today's no-marker rule because of its update call"; the plan now says session is measured without it
Review declined: hook_work.py:419 hook_work.py:615 .hooks/tool_setup.py:489 the dead proxy reaches tool downloads, and matching nonzero exits still get a verdict :: the coordinator asked that "its network goes to a dead port"; every tool is installed on the measuring Mac, and base, head and control all exit 1 on develop before this change, so the verdict rule is outside this change
Review declined: .hooks/project_files.py:87 .hooks/dependency_graph.py:449 setup.py:848 .hooks/gate_config.py:974 .hooks/gate_config.py:978 .hooks/project_setup.py:420 .hooks/gate_config.py:128 a project's own file inside `.hooks/` or inside an installed skill folder leaves the listing :: those folders are Hard Eng's installed folders as `installed_paths` already defines them for Semgrep, the hot-path rules and the skill-size rule; this change reuses that one owner, and the coordinator's decision for this change reads "Hard Eng's rules already exempt those folders, so any caller that still reads them is probably a bug"; a project's own skill in its own folder stays listed
Review declined: hook_work.py:797 .hooks/project_setup.py:97 .hooks/dependency_graph.py:449 an empty file in a padded installed folder can change gate discovery in a base that still lists installed folders :: only while the base predates this change and the head adds a file that discovery reads in an installed folder; then base and head end with different outcomes, and hook_work gives no verdict, never a false "yes"; after this change both sides leave the installed folders out of the listing
Review declined: features/listing-cost/PLAN.md:68 equal counts after padding cannot show the cost for each file :: the plan records that cost separately, unpadded: +9 pre-push calls for two files, in Verification and in the Decision
Review declined: hook_work.py:121 a fresh depth-1 worktree can lack the base skill pin, so hook_work stops before any hook runs :: only when the two compared commits pin different skill commits; hook_work then stops with the exact fetch command and reports no count, never a wrong one; a fetch inside hook_work would add a fallback and network use to a tool that sends its runs to a dead port
Review declined: .hooks/push_text.py:279 .hooks/push_text.py:99 .hooks/ship_actions.py:528 features/listing-cost/PLAN.md:45 a follow-up push that CI checks, after a cached local pass, opens the source file once more and skips the runner offset :: one fixed open for each check on that path, not a cost for each installed file, which is this change's outcome; the same `load_groups` call there lists no installed files, so it does far less work than before; the measured pre-push path opens fewer files than develop
Review declined: hook_work.py:122 a checkout with uninitialized submodules stops at a skill the case never installs :: only in a Hard Eng checkout whose submodules were never set up; hook_work then stops with the init step and reports no count, never a wrong one
Review declined: hook_work.py:249 hook_work.py:230 .hooks/doc_checks.py:169 a project's own skill submodule under `.agents/skills/` leaves the measured clone :: both sides lose the same folder, so the verdict cannot change; it needs a project that tracks its own skill as a submodule there
Review declined: hook_work.py:110 hook_work.py:822 the init step does not name the source checkout when `--source` points elsewhere :: error wording only; the run still stops with no count

## Risks + recovery

`os.walk`, `scandir` and `rglob` could differ on links, case or unreadable folders. Recovery: fixtures with each kind give the same output from the old and new code. A caller that needs installed files would lose them. Recovery: each caller's output was compared, and the two that can need them keep the full listing.

## ux_reference

N/A — hook internals; no visible UI.

## Verification

Result: Passed
Evidence: hook_work on one installed project, against develop: pre-push 656,863 to 582,553 calls and 659 to 658 file opens; session 313,770 to 271,883 calls, one import and 6 regex compiles fewer; guard equal; all three "counts head <= base: yes" with CPU inside the control band; stop has no verdict, as it finds nothing to check. A probe of every file open named the one that the install listing adds, the source file in `load_groups`; `runner_text` now opens two files fewer on that path. With the source file kept and before the empty-file step, two added installed files cost +9 pre-push calls (noise 0), the floor in the Decision. With the empty-file step: head against head plus the two dummy files, pre-push 582,875 calls and 658 file opens on both sides, session +17 (noise 132), guard 0, all "yes"; head against a scratch commit that brings back the old `Path` for each name in `regular_files`, pre-push +4,836 calls (noise 34) and session +14,018 (noise 194), both "no", so the step hides no real cost. Pre-push exits 1 on every side at the project's own config rule, so the gates after the config load were not measured. `check --quick` with the base and the head hooks gave the same exit code and output on 4 installed projects; each stopped at a config rule that develop adds, so no gate ran after the config load. Semgrep performance rules: no findings on the 9 changed hook files. The #1198 test commits: the 52 gate memory tests pass; a probe gives 2 for the scheduler and 10 when every gate may start, and 4 with recorded peaks but 2 when the pool holds two workers.
E2E: N/A — no user journey changes.
Real service: N/A — the change calls no outside service.
AI calls: N/A — no AI call.
Retro: (1) hook_work clones replaced `.hooks` and lost the case's source file, so the work that real installs do in `installed_files` was never measured, and the first profile pointed away from the brief's right lead → fixed here: hook_work keeps the source file for pre-push, guard and stop, with a test. (2) Two edits pushed `gate_config.py` and `mcp_setup.py` over the 1,000-line limit, found only by a side comparison → None — the Complete check holds the file-length gate; the edits were made smaller.

Delivery target: Merge
Delivery: Pending — required remote proof.
