# Let delivered find the screen proof that ready accepted, from any checkout

Status: Complete

## Outcome + scope

After `ship --stage ready` passes for a head, `ship --stage delivered` for the merge of that head passes from any checkout of the same repository, also after the task worktree is removed. It needs no new capture and no new `look`. It passes only when what merged is what ready proved. Delivered still refuses when there never was proof, when the After images in the PR body are not the proved ones, and when a UI file of the merge commit differs from the head. Non-goals: a new flag or mode, a change to the merge commit route or the later base commit route, and the base commit that the unchanged pair is judged against after a merge.

## Sources + coverage

Sources: the maintainer's brief in session, read in full. It reports a fault from an installed project: a change passed ready at its head with a clean `look` on 27 After images and measured captures in the task worktree. The merge request was merged and the worktree removed. Delivered, run from the main checkout, refused: "27 After images ... match no measured capture in .hard-eng/browser". The only route it gave was a new capture and a new `look` at the merge commit.
Reviewer: N/A — one source, a single fault with a stated outcome.
Deliverables: None

- Delivered passes from the main checkout after the worktree is gone, with no new capture or look: In scope — Delivered passes from the main checkout after the task worktree is gone
- No proof at all still refuses: In scope — Delivered refuses when ready never passed and the worktree is gone
- After images that ready did not prove still refuse: In scope — Delivered refuses an After image that ready did not prove
- Merged UI content that differs from what ready proved refuses: In scope — Delivered refuses when the merge changed a UI file since ready
- The same fault in the look record: In scope — Delivered passes from the main checkout on a look carried to the head
- The same fault in other proofs that delivered reads: In scope — Delivered passes from the main checkout on the unchanged pair of ready

## Repository context

Owners:
- `.hooks/ui_proof.py` owns `ui_evidence`, which judges ready and delivered for GitHub and GitLab alike, and `browser_record_files`, the one reader of capture records. The new context variable and `captures_from` sit beside it.
- `.hooks/ship_evidence.py` now owns `keep_captures` (ready keeps the records it judged) and `kept_captures` (delivered finds them).
- `.hooks/capture_fresh.py` owns `tree_changes` and now `merge_change_problem` and `named_files`.
- `.hooks/challenge.py` `store` gives the folder in the Git common dir, beside the look records.

Cause: the capture records live in `<checkout>/.hard-eng/browser`, one folder for each worktree. `browser_record_files(root)` read only the folder of the checkout that runs the command. Delivered from the main checkout read the main checkout's folder, which never held the task's captures, and the task's folder was gone. The look records were found, because they live in the Git common dir.

Same cause: searched every reader of `browser_record_files` that delivered reaches at the head. Three proofs had the cause. (1) The measured check of the After images (`measured_digest_problem`). (2) The plan's unchanged pair (`unchanged_problem`). (3) A look record that carries from an earlier head (`look_records.carried_record`): it compares the reviewer's inputs again, and those inputs include the ring boxes, measured values and capture notes of the capture records. A look record of the head itself was not hit. `look_dispute.cites_hold` and the plan reads use git only. `later_base_commits` reads the checkout's records on purpose: they name the commits that a new capture was taken at. All three are fixed by the one change to `browser_record_files`.

Decision:
- Kept proof. When ready passes, `keep_captures` writes the capture records that it judged to `<git common dir>/hard-eng/browser/<head>/`: every width of each capture set that holds an After image, and both sets of the plan's unchanged pair. Each pass replaces the folder, so it holds the last proof of that head. Only the JSON records are kept, no images. Stored state is needed: the files that held the proof are gone, and nothing else holds them. The look record is not enough: its measured line comes from `measure_verdict`, which falls back to every capture set and checks neither each width nor the route, so trusting it would loosen ship.
- Same judge. At delivered, the head is judged by the same `ship_problem` as before. Only the folder that `browser_record_files` reads changes, through a context variable set for the head judgment alone. This is the pattern of `retry_native_heads` in the same function. The kept records pass only the checks that passed at ready: each counts at the head, has no finding, has every width and shows the plan's route. An After image of the body that is not among them matches no capture.
- Source choice. The kept folder is read when it exists; else the checkout's folder, as before (ready before this release, or a project with a native screen). There is no second try: a failure on the kept folder is not judged again on the checkout.
- Merge check. At delivered, before the head is judged, `merge_change_problem` compares the head with the merge commit. A file under `ui_paths` that differs refuses, with its name. When git cannot compare the two, it refuses with that reason. The merge commit route and the later base commit route then run as before. This check is new for every delivered run, also with the records in the checkout: before, a passing head was never compared with the merge commit. It counts only files under `ui_paths`, the maintainer's words "the UI files"; a first version that counted every file that is not known to leave the screen alone failed `tests/test_ui_capture_match.py::test_unchanged_pair_uses_pr_base_sha_after_merge`, where the base gained a text file before the merge.
- Thread safety: a context variable is not passed to worker threads. Inside the head judgment only the downloads of attachments run in threads, and they read no capture record.

Single source: `browser_record_files` is still the one reader of capture records; `tree_changes` is the one diff of two commits; `named_files` now names files for both `not_current_reason` and the merge check. Searched `.hooks/` for other readers of `.hard-eng/browser` on the delivered path; none.

Escaped bug: the fault is on `main`. The tests of delivered built the captures and the look in the checkout that ran delivered, so no test removed the task worktree between ready and delivered. The new tests run ready in a linked worktree, merge in the main checkout, remove the worktree and run delivered from the main checkout.

## Decisions + authorization

Blockers: None
Handoff: None
Authority: Explicit: the maintainer asked for this fix and its release in session.

## Acceptance + steps

- [x] Delivered passes from the main checkout after the task worktree is gone → `tests/test_delivered_captures.py::test_delivered_passes_from_the_main_checkout_after_the_task_worktree_is_gone`
- [x] Delivered refuses when ready never passed and the worktree is gone → `tests/test_delivered_captures.py::test_delivered_refuses_when_ready_never_passed_and_the_worktree_is_gone`
- [x] Delivered refuses an After image that ready did not prove → `tests/test_delivered_captures.py::test_delivered_refuses_an_after_image_that_ready_did_not_prove`
- [x] Delivered refuses when the merge changed a UI file since ready, and names it → `tests/test_delivered_captures.py::test_delivered_refuses_when_the_merge_changed_a_screen_file_since_ready`
- [x] Delivered passes from the main checkout on a look carried to the head → `tests/test_delivered_captures.py::test_delivered_passes_from_the_main_checkout_on_a_look_carried_to_the_head`
- [x] Delivered passes from the main checkout on the unchanged pair of ready → `tests/test_delivered_captures.py::test_delivered_passes_from_the_main_checkout_on_the_unchanged_pair_of_ready`
- [x] A PR that changed no UI file still passes delivered after another PR changed a UI file on the base: the merge commit route judges it there, where it needs no screen proof → `tests/test_delivered_captures.py::test_a_pr_that_changed_no_ui_file_passes_delivered_after_a_ui_change_on_the_base`
- [x] A merged PR with a base change outside `ui_paths` still passes on the proof of its head → `tests/test_ui_capture_match.py::test_unchanged_pair_uses_pr_base_sha_after_merge`
- [x] The merge commit route and the later base commit route are unchanged → `tests/test_merged_ui_route.py::test_delivered_passes_with_a_clean_capture_and_look_at_the_merge_commit`, `tests/test_merged_ui_route.py::test_delivered_passes_at_a_later_base_commit_when_the_merge_commit_has_a_true_finding`

## Baseline + execution

Result: Passed
Evidence: On `origin/develop` (`7cb1ba44d`), with the new tests copied in, four of the six new tests failed with the reported refusal ("matches no measured capture in .hard-eng/browser", and for the unchanged pair "has no measured record at 390 px"); the two refusal tests passed, since they guard what already refused. A seventh test, added after them, guards a PR that changed no UI file against the new merge check; it passed on the change as first written.
Execution: One session, tests first.

## Risks + recovery

- The kept folder holds a copy of local records. A record can be written by hand, as in the checkout before; ship judges the copy by the same rules, so the trust does not change.
- The kept folders grow by one small folder of JSON records for each head that passes ready with a web screen. Nothing removes them, as nothing removes the look records beside them.
- The new merge check refuses a merged PR whose merge commit differs from the head in any file under `ui_paths`, also one that the PR did not change. So a UI PR merged after another UI PR takes the merge commit route. The refusal prints the merge commit route, which judges the merged screen.
- After a merge, the unchanged pair is judged against `merge_base` of the head and the remote base, which can be the head itself when the PR carries no base sha. That is a different cause and is not changed here.

Recovery: revert the commit on `develop`. The old code ignores the kept folders.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Passed
Evidence: red first, as under Baseline. With the change, 323 of 323 tests pass in the ship and screen proof files: `tests/test_delivered_captures.py`, `tests/test_merged_ui_route.py`, `tests/test_ui_quality.py`, `tests/test_shipping_delivered.py`, `tests/test_shipping_ui_evidence.py`, `tests/test_capture_freshness.py`, `tests/test_gitlab_ship.py`, `tests/test_local_ui_proof.py`, `tests/test_delivered_design.py`, `tests/test_record_store_shared.py`, `tests/test_ui_capture_match.py`, `tests/test_look_carry.py`, `tests/test_look_stale.py`, `tests/test_shipping.py` and `tests/test_ship_routes.py`. `ruff check` and `pyrefly check .hooks tests` report no error.
E2E: N/A — no interactive journey; the tests run `shipping.verify` against a fake forge in real git repositories with a linked worktree.
Real service: N/A — the change calls no outside service.
Retro: The proof of a stage lived in a per-worktree folder, while the next stage runs where the work ends, often in the main checkout. When a stage keeps a proof for a later stage, keep it where every checkout of the repository finds it, and test the later stage from another checkout after the first one is gone.

Delivery target: Merge
Delivery: Pending — quick, static and Complete checks, PR to `develop`, CI, then a release to `main`.
