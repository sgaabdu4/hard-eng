# Scope installed project scans

Status: Complete

## Outcome + scope

Scope whole-project checks to project files in an installed project. Preserve project-owned skills and rules, Hard Eng's source checks and the installer's local-edit refusal.
Journeys: N/A — repository hook scan logic.

## Sources + coverage

Sources: Hard Eng issue #1357, read in full.
Reviewer: N/A — one short issue.
Deliverables: None.

- Installed and source coverage: In scope — Skip installed paths in whole-project scans and preserve source and project coverage
- Shared prefixes: In scope — Keep one owner for the installed prefixes
- Local edit: In scope — An installed file edited locally still triggers the install refusal
- Hook cost: In scope — Stop and pre-push make fewer calls and every entry stays within its budget

## Repository context

Owners: `.hooks/project_files.py` owns project paths. `.hooks/whole_project.py` and `.hooks/requirement_registry.py` own the scans. Setup and update own installed file integrity.
Same cause: #1357. The comment pre-scan speed fix in `features/fold-barriers/PLAN.md` helped each pre-push run, but its file list still includes installed files. The installed standard case also exposed file-name matching and registry ID and copy scans of the same files.
Single source: Move the identical prefix definitions from comments, formal gates, property-test guards, SQL invariants, UI rules and text walls to `.hooks/project_files.py` and update their readers. Scan exclusions use its existing installed path list. It reads the install record and uses the recorded skill names.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Implement and commit under the issue #1357 brief. The user approved push and PR creation into develop. The coordinator owns merge.

## Acceptance + steps

- [x] Regression: Skip installed paths in whole-project scans and preserve source and project coverage (#1357) through `tests/test_strict_refusals.py::test_whole_project_scans_scope_installed_files`, `tests/test_requirements.py::test_registry_scans_scope_installed_files`, `.hooks/whole_project.py` and `.hooks/requirement_registry.py`.
- [x] Logic: Keep one owner for the installed prefixes (#1357). N/A — the ownership diff and a search for the definition prove this directly.
- [x] Logic: An installed file edited locally still triggers the install refusal (#1357). Run `tests/test_update_refusal_steps.py::test_already_differs_names_no_update_commit`.
- [x] Logic: Stop and pre-push make fewer calls and every entry stays within its budget (#1357). N/A — measure the real hooks with `uv run python hook_work.py --base origin/develop`.

## Baseline + execution

Result: Passed
Evidence: `python3 .hooks/hard-eng.py check --base origin/develop` passed the file and history secret scans on the unchanged branch. The installed standard case counted 281 installed requirement lines and 276 installed Markdown opens per entry. The file-size check matched 52 installed paths per entry. Pre-push also opened 653 installed text files and sent 299 to the comment block pre-scan. Its Markdown name scan made 3,161 calls on installed paths.
Execution: Run and commit the failing assertions first. Consolidate the prefix definitions in a separate commit, then fix the scan inputs. Run focused checks, the hook measurement, the Complete check and the independent challenge.

## Risks + recovery

Keep the full file list for project links. Exclude the installed hook directory and recorded skill folders. Keep project skill and Claude rule files in the scan when the install record does not identify them as installed.

## ux_reference

N/A — no visual interface changes.

## Verification

Result: Passed
Evidence: Two installed cases failed by assertion on the starting code. Both source cases and the install edit refusal passed. All six final regression cases passed. A focused run passed 130 tests for the registry, comments, rule files and documentation. The quick-check scope test passed. Ruff lint, complexity and annotations passed for changed Python files. Pyrefly and the hot-path scan each found zero issues. The source file-size check, plan and regression commit order, and static Ready check passed.
E2E: Passed — Stop and pre-push reached their gates and passed on the installed standard case on base, head and control.
Real service: N/A — the changed scans call no outside service.
AI calls: N/A — the scans make no AI calls.
Retro: The existing tests missed reads of installed files. The regression cases cover both install and source paths. The review found that the first fix omitted project-owned files. The same tests now cover a project-owned skill's document and requirement references and a local Claude hook. The initial Markdown fixture used a reserved rule file name. It now uses ordinary document names. The initial broad run reached its time limit. The narrower run used the repository's parallel runner and passed. The gate runner keeps its existing import scope and line count. The Stop type check caught a test that called the old install-record interface. The test now counts reads at the file boundary, and all 95 instruction-text cases and the repository type check passed.

The default hook measurements compared `b9fca5b43` and `405123ccc`, with one run per entry. Stop went from 937,230 calls to 908,951 and opened 273 fewer files. Pre-push went from 34,166,037 calls to 33,354,812 and opened 874 fewer files. Session, guard and guard-sibling also passed both the count and CPU checks. Every entry stayed at or below base on imports, opens, process starts and regex compiles. Session did not start the network-dependent updater.

Delivery target: Merge
Delivery: Pending — push and CI review before merge into develop.
