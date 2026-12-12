# The length rule reads only content it has not counted

Status: Complete

## Outcome + scope

HE-FILE-LENGTH counts lines only for content that it has not counted before. A file whose working copy matches the Git index reuses the line count stored for its blob id. A modified, untracked, unmerged, assume-unchanged or skip-worktree file is read from disk, as today. In a tree with no change since the last run, the rule opens no sized source file. The same files pass or fail as before, with the same message. Non-goals: the `lstat` filter of `regular_files`, the generated-file and exception rules, and the 1000-line limit.

## Sources + coverage

Sources: the coordinator's builder brief of 2026-12-11, read in full.
Evidence from the brief: measured in a large private project (8,050 sized files, 1.49 M lines) the rule spent 200 to 240 ms warm and about 1 s cold on reads at each session start, pre-push and check. In `hook_work.py` about 400 of the session's ~530 file opens were this read, so each new hook module added one open and failed "counts head <= base".
- An unchanged tree opens no source file in the length rule: In scope — A second run on an unchanged tree opens no sized source file
- The verdict stays exact after an edit, a racy same-second write and a new file: In scope — An edited file, a racy same-second edit of the same size and a new untracked file are read again
- The verdict stays exact after a rename and a checkout: In scope — A rename and a branch switch give the right verdict
- Hard Eng's own repository still fails on a hook file over 1000 lines: In scope — A committed, clean file over 1000 lines still fails on the second run
- Counts keyed by content identity, stored on disk under the Git folder with an atomic replace, small, unlisted blobs dropped: In scope — The store keeps only the blobs of the current listing
- No in-process cache, no new process start, import or regex on a hook path: In scope — `hook_work.py` on an installed project
- Hook counts, base against head, for session and pre-push: In scope — `hook_work.py` on an installed project
- Warm and cold time on an 8,000-file fixture: In scope — Warm and cold time of the rule on an 8,000-file fixture
- Stop and report if the steady gain is under 50 ms or a hook path needs a new process: In scope — Warm and cold time of the rule on an 8,000-file fixture
Reviewer: N/A — one source.
Deliverables: None

## Repository context

Owners: `.hooks/generated_marks.py` (`listed_with_blobs`, `tracked_index`, `LISTINGS`: the one Git listing of the check); `.hooks/gate_config.py` (`validate_file_sizes`); `.hooks/env_config.py` (`_cached_repo_names`) and `.hooks/backend_queries.py` (`_schema_names`) also read `LISTINGS`.
Evidence: the listing is one `git ls-files -s -z --cached --others --exclude-standard`. Adding `-v --modified` tags each entry (`H` clean, `C` changed or deleted, `?` untracked, lowercase for assume-unchanged, `S` skip-worktree, `M` unmerged) in the same process. On an 8,050-file fixture the tagged call costs about 16 ms more in Git; the reads cost about 240 ms warm.
Same cause: `validate_file_sizes` read every sized file in full on each call, with no record of what it had counted.
CI check owner: `is_ci_env` and `is_gitlab_ci` move from `forge` to `project_files`, which every hook loads; a lazy `forge` import in the listing added 35 imports and 81 regex compiles to a session start (hook_work run 6). `forge` imports `is_gitlab_ci` back, and the six lazy `from forge import is_ci_env` callers import from `project_files`, so they load no `forge` either.
Snapshot marker: `ship_actions.snapshot` sets `HARD_ENG_ONE_COMMIT` to the snapshot folder, a name that `generated_marks` owns beside the listing. Reading `TOOL_OWNER` instead would need it in `project_files`, and `tests/test_capture_freshness.py` keeps a capture's tool setup on its own taking files, which `project_files` is not.
Single source: one entry parser in `generated_marks` serves all four readers of the listing text, which today repeat `entry.partition("\t")[2] or entry`.
Store: one plain text file of `<blob id> <line count>` lines at `<Git common folder>/hard-eng/line-counts`, shared by every work tree. Pre-push checks in a new linked work tree for each push, so a store per work tree would never be warm there. The folder is found from the `.git` folder or file and its `commondir` file, with no process. It is written only when its set of blobs changes, through a temporary file and `os.replace`, and it keeps only the blobs of the current listing. No `.git` found, an unreadable record or a listing of a subfolder → every file is read, as today. No in-process cache, no new import, no new process start, no new regex.
Content identity: a blob id names the bytes, so a rename (`git mv`) or a branch switch that keeps the bytes reuses the count, and one that changes them gives a new blob id or a `C` tag. A racy same-second edit is Git's own racy-index case: `--modified` compares content for an entry whose mtime is not older than the index.

## Decisions + authorization

Blockers: None.
Handoff: Approval
Decision: in Hard Eng's own pre-push snapshot and in a GitHub Actions or GitLab CI job checkout, the listing leaves out `--modified` and takes blob ids from the index only; the snapshot reuses the saved counts; everywhere else it keeps `--modified` — the coordinator, 2026-12-11: "Where Hard Eng runs on a fresh checkout of one commit, the work tree equals the index exactly ... There, skip the `--modified` listing ... Everywhere else, keep the build as it is"
Known cost: a new task work tree's first session still re-hashes its racily clean files once, until an index write settles them. Measured in a just-made tree, warm store: the case copy 36-37 ms before, 59-64 ms after; 50 sources with 300 MB of tracked binaries 21-23 ms before, 141-507 ms after. The coordinator chose to leave it, with no detection for it.
CI change after review rounds 3 and 5: a GitHub Actions or GitLab CI job reads every sized file from disk and saves no count, in whichever folder it checks, so a checkout under `path:` counts too. Its store starts empty in each job, so reuse gained nothing there, and a workflow step that rewrites a tracked source would have saved the rewritten count under the committed blob id.
Order slip: the plan row for a new linked work tree (commit 6733848e1) went in after its code (d3187baa9), against the builder rule that a row comes first; its test failed on develop code before the fix.

Review declined: .hooks/generated_marks.py:183 two clean paths can share a blob id while their checkout bytes differ, as with a `working-tree-encoding` UTF-16 copy of a UTF-8 file :: a niche case: it needs the same content tracked at two paths with different checkout filters and a count at the 1000-line edge; the owner's standing goal says to ignore niche cases in challenges, and an exact fix would need a read of every file again
Review declined: .hooks/generated_marks.py:139 .hooks/project_files.py:154 tests/test_line_counts.py:44 a generator that rewrites a file with the same bytes leaves stale index stat data, so `--modified` tags it and each check reads it again :: the verdict stays exact, and only those files fall back to the read that every file got before this change; the next `git status`, `git add` or commit refreshes the index; a fix would need new stored stat data, which the review rules refuse
Review declined: .hooks/change_size.py:942 the requirement-test lookup refactor is not part of the length change :: the `types` gate of the Stop hook reported this empty map on a file this branch changes, and AGENTS.md says to repair every code finding in its own commit; the refactor is that repair, commit `The plan test lookup reads requirement tests only when the plan names requirements`
Review declined: .hooks/ship_actions.py:79 the `advertised` type annotation changes a lookup that the length rule never calls :: this branch now changes `ship_actions.py` (the snapshot sets `ONE_COMMIT`), and pyrefly reports the empty list there as a finding in a changed file; AGENTS.md says to repair every code finding in its own commit, which commit `The advertised heads list in ship_actions has a known type` does
Authority: Autonomous: the coordinator's builder brief of 2026-12-11 asks for this change, and the coordinator chose the route for just-made trees on the same day; the stop line is a steady-state gain under 50 ms on the 8,000-file fixture or a new process start on a hook path.

## Acceptance + steps

- [x] A second run on an unchanged tree opens no sized source file → `tests/test_line_counts.py::test_an_unchanged_tree_opens_no_sized_source_on_the_second_run`
- [x] A committed, clean file over 1000 lines still fails on the second run, with the same message → `tests/test_line_counts.py::test_a_stored_count_over_the_limit_still_fails`
- [x] An edited file, a racy same-second edit of the same size and a new untracked file are read again and judged on their new text → `tests/test_line_counts.py::test_an_edit_is_counted_again`, `tests/test_line_counts.py::test_a_same_second_edit_of_the_same_size_is_counted_again`, `tests/test_line_counts.py::test_a_new_untracked_file_is_counted`
- [x] A rename and a branch switch give the right verdict → `tests/test_line_counts.py::test_a_rename_and_a_branch_switch_keep_the_verdict`
- [x] Hard Eng's pre-push snapshot names its folder in `HARD_ENG_ONE_COMMIT`, which `generated_marks` owns, and lists without `--modified` and reads only blobs with no saved count → `tests/test_line_counts.py::test_a_pre_push_snapshot_reads_only_blobs_with_no_saved_count`
- [x] A CI job checkout, also one nested under the workspace, lists without `--modified`, reads its files from disk and saves no count, so a rewritten source cannot store a wrong count → `tests/test_line_counts.py::test_a_ci_job_checkout_reads_its_files_and_saves_no_count`
- [x] A CI job judges any folder from disk, also outside its workspace and inside a snapshot that it makes, as `mutation` does → `tests/test_line_counts.py::test_a_ci_job_judges_any_checkout_from_disk`, `tests/test_line_counts.py::test_a_snapshot_inside_a_ci_job_saves_no_count`
- [x] A new linked work tree, as pre-push makes, reuses the shared counts → `tests/test_line_counts.py::test_a_new_linked_work_tree_reuses_the_shared_counts`
- [x] The store keeps only the blobs of the current listing, and a damaged store (odd words, bytes that are not UTF-8, a negative count) falls back to reads → `tests/test_line_counts.py::test_the_store_drops_unlisted_blobs`, `tests/test_line_counts.py::test_a_damaged_store_reads_every_file`
- [x] A cold run reads each blob once, also when two paths hold it → `tests/test_line_counts.py::test_a_cold_run_reads_each_blob_once`
- [x] Every reader of the listing text still gets plain names for untracked files → `tests/test_line_counts.py::test_listing_readers_get_untracked_names`
- [x] `hook_work.py` on an installed project: session and pre-push file opens and process starts, base against head → N/A — a measure, not a test: the hook counts go in Verification
- [x] Warm and cold time of the rule on an 8,000-file fixture, before and after → N/A — a measure, not a test: the times go in Verification

Steps:

1. Commit this plan.
2. Add the red tests and see them fail on `origin/develop` code.
3. Tag the listing, add the shared entry parser and the count store in `generated_marks`, and use them in `validate_file_sizes`. Run the focused tests.
4. Run the static gates, Semgrep `performance.yaml` on the changed hook files, `hook_work.py` and the fixture timings.
5. Up to 2 `challenge --local` rounds.

## Baseline + execution

Result: Passed
Evidence: 2026-12-11, origin/develop 39dba84f0: the `Hard Eng`, `Canary`, `Release source` and `PR text` runs passed.
Execution: A landing builder, this session; the coordinator joins and ships.

## Risks + recovery

A stale or racily clean index makes `ls-files --modified` compare file content in Git on each call, until an index write a second or more after the checkout settles it. Git then hashes every such tracked file, binaries included, so the cost follows the tracked bytes, not the sources: a just-made work tree of a repository with 300 MB of tracked binaries costs 120 to 480 ms more CPU than the base reads. Hard Eng's pre-push snapshot and CI job checkouts skip that compare (see Decision). The snapshot trusts the index, since its preparation links only untracked local files and submodules; a CI job reads every sized file from disk, as before this change. Work trees share one store, and each run keeps only the blobs that it counted; two work trees on far-apart branches read the files that differ on each turn and rewrite the store. A switch back to an older branch reads the files that differ once more. Undo: revert the commits; the store is a plain file under the Git folder and nothing reads it after a revert.

## ux_reference

N/A — no visible UI; a check's file reads.

## Verification

Result: Passed
Evidence: after the rebase onto origin/develop `be5259211`: 57 test files that name the changed modules plus the React Doctor hook test, 2379 passed, 0 failed (`uv run pytest -q -p no:randomly`); `ruff format --check` and `ruff check` on the 15 changed files pass; pyrefly 1.5.2 0 diagnostics; Semgrep `performance.yaml` 0 findings on the 14 changed hook files; `challenge --local` clean at `4f5501802`. The builder's runs before the rebase: 216 focused test files 8,388 passed, 0 failed; 8 challenge rounds, the last clean; `hook_work.py` run 7 on a real installed project, pre-push, session and guard all "counts head <= base: yes; CPU difference inside the control band: yes", session file opens 529 -> 139; 8,050-file fixture, rule alone warm 214-265 ms -> 7-8 ms, cold 1.08-1.29 s -> 8-9 ms, listing plus rule cold 1.27-1.69 s -> 0.20-0.25 s; pre-push snapshot, 300 MB fixture 60 -> 13 opens and case copy 204 -> 13 opens.
Retro: Run `hook_work.py` and the fresh-tree timing before the first review, since both found a design fault (a lazy import, a racily clean work tree) that a test could not show; and put a new shared name in a module every hook already loads.
E2E: N/A — a check's file reads, proved by tests on real Git repositories.
Real service: N/A — no outside service is called.

Delivery target: Merge
Delivery: Pending — required remote proof.
