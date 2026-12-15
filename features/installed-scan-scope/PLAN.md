# Scope installed project scans

Status: Complete

## Outcome + scope

Scope whole-project checks to project files in an installed project. Preserve Hard Eng's source checks and the installer's local-edit refusal.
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
Single source: Move the identical prefix definitions from comments, formal gates, property-test guards, SQL invariants, UI rules and text walls to `.hooks/project_files.py` and update their readers. The existing install record signals an installed project.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Implement and commit locally under the issue #1357 brief. The coordinator owns push, PR and merge.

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

Keep the full file list for project links and keep dedicated checks for project skills and plugin settings.

## ux_reference

N/A — no visual interface changes.

## Verification

Result: Passed
Evidence: Two installed cases failed by assertion on the starting code. Both source cases and the install edit refusal passed. All six final regression cases passed. A focused run passed 130 tests for the registry, comments, rule files and documentation. The quick-check scope test passed. Ruff lint, complexity and annotations passed for changed Python files. Pyrefly and the hot-path scan each found zero issues. The source file-size check, plan and regression commit order, and static Ready check passed.
E2E: Passed — The installed standard case passed Stop and pre-push on base, head and control. All five entries met the count and CPU limits.
Real service: N/A — the changed scans call no outside service.
AI calls: N/A — the scans make no AI calls.
Retro: The existing tests missed reads of installed files. The regression cases cover both install and source paths. The initial Markdown fixture used a reserved rule file name. It now uses ordinary document names. The initial broad run reached its time limit. The narrower run used the repository's parallel runner and passed. The source file-size check covers the import move. The gate runner keeps its existing import scope and line count.

The default hook measurement compared `d35dc2471` and `acd334c37`. Stop went from 934,934 calls to 902,498 and from 792 file opens to 513. Pre-push went from 34,164,925 calls to 33,335,167 and from 3,595 file opens to 2,664. Imports, process starts and regex compiles stayed within budget at every entry. Both timed passes passed the CPU comparison. The rebase onto `b9fca5b43` left both sides' hook, harness, gate and standard case setup inputs unchanged.

Delivery target: Merge
Delivery: Pending — push and CI review before merge into develop.
