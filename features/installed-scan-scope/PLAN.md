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
Single source: Move the identical prefix definitions from comments, formal gates, property-test guards, SQL invariants, UI rules and text walls to `.hooks/project_files.py`. Setup records the same file list it copies. The scan reads that list from the existing install record.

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

Keep the full list for project link targets and for flags that a project doc names after a branch removes a use. The scans exclude exact installed file names. Older install records identify only installed skills, so the new scans keep all other files in scope until setup writes the file list.

## ux_reference

N/A — no visual interface changes.

## Verification

Result: Passed
Evidence: Two installed cases failed by assertion on the starting code. Both source cases and the install edit refusal passed. All six final regression cases passed. A focused run passed 130 tests for the registry, comments, rule files and documentation. The quick-check scope test passed. Ruff lint, complexity and annotations passed for changed Python files. Pyrefly and the hot-path scan each found zero issues. The source file-size check, plan and regression commit order, and static Ready check passed.
E2E: Passed — Stop and pre-push reached their gates and passed on the installed standard case with the exact file list.
Real service: N/A — the changed scans call no outside service.
AI calls: N/A — the scans make no AI calls.
Retro: The existing tests missed reads of installed files. The regression cases cover both install and source paths. The review found that the first fix omitted project-owned files. The same tests now cover a project-owned skill's document and requirement references and a local Claude hook. The initial Markdown fixture used a reserved rule file name. It now uses ordinary document names. The initial broad run reached its time limit. The narrower run used the repository's parallel runner and passed. The gate runner keeps its existing import scope and line count. The Stop type check caught a test that called the old install-record interface. The test now counts reads at the file boundary, and all 95 instruction-text cases and the repository type check passed.

The second review found that the shortcut still hid custom hook files and missed installed Claude rules. The installer now records exact files. Regression tests cover custom hooks, same-name Codex skills, CLI flag references, and environment scans. Six cases failed before the correction. All nine passed after it, and a broader run passed 192 focused tests. The Writing Great Skills Reader's two clarity findings were addressed.

The default hook measurements compared `b9fca5b43` and `3f38946d`. Stop went from 934,934 calls to 912,101 and opened 277 fewer files. Pre-push went from 34,165,459 calls to 33,356,676 and opened 885 fewer files. Every entry passed both count and CPU checks. Session did not start the network-dependent updater. The subsequent rebase brought in #1343's benchmark and cache changes.

The follow-up review found that removing a workflow's use of `--no-merge` falsely flagged a project doc while installed code still defined the flag. The regression reproduced that finding. The doc check now consults the remaining listed source and config files when a project doc names an apparently removed flag. Both regression cases passed, including the refusal for a flag absent from all listed files. The focused documentation suite passed all 40 tests.

Delivery target: Merge
Delivery: Pending — push and CI review before merge into develop.
