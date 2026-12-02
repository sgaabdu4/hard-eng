# Let delivered find the screen proof that ready accepted, from any checkout that holds the merge

Status: Complete

## Outcome + scope

After `ship --stage ready` passes for a head, `ship --stage delivered` for the merge of that head passes from any checkout of the repository that holds the merge, also after the task worktree is removed. It needs no new capture and no new `look`. Delivered now does from such a checkout what it did before from the task worktree. It still reads the plan from the checkout, as before, so a checkout that has not fetched the merge is refused for a plan that the PR added, as for a PR with no screen. What it compares is unchanged: it judges the proof of the head as before, and it does not compare the head with the merge commit. Delivered still refuses when there never was proof, and when the After images in the PR body are not the proved ones. Non-goals: a new flag or mode, a new comparison of the head with the merge commit, a change to the merge commit route or the later base commit route, and the base commit that the unchanged pair is judged against after a merge.

## Sources + coverage

Sources: the maintainer's brief in session, read in full. It reports a fault from an installed project: a change passed ready at its head with a clean `look` on 27 After images and measured captures in the task worktree. The merge request was merged and the worktree removed. Delivered, run from the main checkout, refused: "27 After images ... match no measured capture in .hard-eng/browser". The only route it gave was a new capture and a new `look` at the merge commit.
Reviewer: N/A — one source, a single fault with a stated outcome.
Deliverables: None

- Delivered passes from the main checkout after the worktree is gone, with no new capture or look: In scope — Delivered passes from the main checkout after the task worktree is gone
- No proof at all still refuses: In scope — Delivered refuses when ready never passed and the worktree is gone
- After images that ready did not prove still refuse: In scope — Delivered refuses an After image that ready did not prove
- The same fault in the look record: In scope — Delivered passes from the main checkout on a look carried to the head
- The same fault in other proofs that delivered reads: In scope — Delivered passes from the main checkout on the unchanged pair of ready
- Review point: a look record that reads more images than the PR attaches: In scope — Delivered passes on a carried look that reads an image the PR does not attach
- Review point: the merge commit route after a fast-forward merge: In scope — A fast-forward merge keeps the route of a new capture at the merge commit
- Review point: no copy when no capture record was judged, and one parser of the unchanged pair: In scope — Ready keeps no capture copy when no visible change judged the pair

## Repository context

Owners:
- `.hooks/ui_proof.py` owns `ui_evidence`, which judges ready and delivered for GitHub and GitLab alike, and `browser_record_files`, the one reader of capture records. The new context variable and `captures_from` sit beside it.
- `.hooks/ship_evidence.py` now owns `keep_captures` (ready keeps the records it judged) and `kept_captures` (delivered finds them). `merged_problem` moved here from `ui_proof.py`, beside `later_base_commits` that it calls, to keep `ui_proof.py` under 1000 lines; its text and logic are the same, except that it now always judges the merge commit.
- `ui_proof.pair_stems` is the one parser of the unchanged pair's capture names, for `unchanged_problem` and `keep_captures`. `ui_proof.visible_changes` is the one list of visible changes, for `ship_problem` and `keep_captures`.
- `.hooks/challenge.py` `store` gives the folder in the Git common dir, beside the look records.

Cause: the capture records live in `<checkout>/.hard-eng/browser`, one folder for each worktree. `browser_record_files(root)` read only the folder of the checkout that runs the command. Delivered from the main checkout read the main checkout's folder, which never held the task's captures, and the task's folder was gone. The look records were found, because they live in the Git common dir.

Same cause: searched every reader of `browser_record_files` that delivered reaches at the head. Three proofs had the cause. (1) The measured check of the After images (`measured_digest_problem`). (2) The plan's unchanged pair (`unchanged_problem`). (3) A look record that carries from an earlier head (`look_records.carried_record`): it compares the reviewer's inputs again, and those inputs include the ring boxes, measured values and capture notes of the capture records. A look record of the head itself was not hit. `look_dispute.cites_hold` and the plan reads use git only. `later_base_commits` reads the checkout's records on purpose: they name the commits that a new capture was taken at. All three are fixed by the one change to `browser_record_files`.

Decision:
- Kept proof. When ready passes, `keep_captures` writes the capture records that it judged to `<git common dir>/hard-eng/browser/<head>/`: every width of each capture set that holds an After image or an image of the look record whose block the PR body holds, and both sets of the plan's unchanged pair when a visible change judged it. A carried look record compares the inputs of all its images again, so it needs the records of images that the PR does not attach. Each pass replaces the folder, so it holds the last proof of that head; a pass that judged no capture record writes none. Only the JSON records are kept, no images. Stored state is needed: the files that held the proof are gone, and nothing else holds them. The look record is not enough: its measured line comes from `measure_verdict`, which falls back to every capture set and checks neither each width nor the route, so trusting it would loosen ship.
- Same judge. At delivered, the head is judged by the same `ship_problem` as before. Only the folder that `browser_record_files` reads changes, through a context variable set for the first judgment of the head alone. The judgments of the merge route read the checkout, as before; the merge commit is now judged also when it is the head (a fast-forward merge), so a new capture there still counts. This is the pattern of `retry_native_heads` in the same function. The kept records pass only the checks that passed at ready: each counts at the head, has no finding, has every width and shows the plan's route. An After image of the body that is not among them matches no capture.
- Source choice. The kept folder is read when it exists; else the checkout's folder, as before (ready before this release, or a project with a native screen). There is no second try: a failure on the kept folder is not judged again on the checkout.
- No merge comparison. Delivered judged a passing head without comparing it with the merge commit before this change, from the task worktree. It still does. A check that refused a UI file that differs between the head and the merge commit was tried and removed: it was new strictness that the outcome does not need, and it sent each UI PR that merges after another UI PR to a new capture and a new `look`.
- Thread safety: a context variable is not passed to worker threads. Inside the head judgment only the downloads of attachments run in threads, and they read no capture record.

Single source: `browser_record_files` is still the one reader of capture records, and `challenge.store` the one place of records in the Git common dir. Searched `.hooks/` for other readers of `.hard-eng/browser` on the delivered path; none.

Escaped bug: the fault is on `main`. The tests of delivered built the captures and the look in the checkout that ran delivered, so no test removed the task worktree between ready and delivered. The new tests run ready in a linked worktree, merge in the main checkout, remove the worktree and run delivered from the main checkout.

## Decisions + authorization

Blockers: None
Handoff: None
Authority: Explicit: the maintainer asked for this fix and its release in session.

Review declined: .hooks/ui_proof.py:955 tests/test_delivered_captures.py:124 delivered accepts another image of a saved capture set that ready did not check :: delivered judged this the same way from the task worktree, which held every width of the set: the other image passes only with its own measured record at the head and its own clean look record. The saved copy holds what the worktree held for those sets and nothing more. A list of the image hashes that ready checked would be new stored state and a new refusal that the released code does not have.

Review declined: .hooks/ui_proof.py:986 .hooks/ship_scope.py:223 .hooks/gitlab_ship.py:740 .hooks/ship_actions.py:976 the capture records are saved when the screen proof passes, before the other checks of ready :: the copy proves nothing by itself: delivered judges it again in full, as it judged the records of the task worktree, which were there whether ready passed or not. The CI and review checks of ready are not screen proof, and delivered runs its own checks of the merged revision.

Review declined: .hooks/ship_scope.py:39 tests/test_delivered_captures.py:47 delivered refuses a plan that the checkout does not hold yet :: delivered read the plan from the checkout before this change, and a checkout that has not fetched the merge is refused the same way for a PR with no screen. The plan now says that delivered works from a checkout that holds the merge. To read the plan from the PR revision is a wider change than this fault needs.

Review declined: .hooks/ship_evidence.py:204 ready selects the unchanged pair a second time when it saves the copy :: there is one parser now: the copy step and the check both call `pair_stems` and `visible_changes`. The second call costs one more read of the changed files and of one plan section, in a run that waits on the forge. To pass the judged records from the check to the copy step would thread a value through five functions for no change in what is saved.

## Acceptance + steps

- [x] Delivered passes from the main checkout after the task worktree is gone → `tests/test_delivered_captures.py::test_delivered_passes_from_the_main_checkout_after_the_task_worktree_is_gone`
- [x] Delivered refuses when ready never passed and the worktree is gone → `tests/test_delivered_captures.py::test_delivered_refuses_when_ready_never_passed_and_the_worktree_is_gone`
- [x] Delivered refuses an After image that ready did not prove → `tests/test_delivered_captures.py::test_delivered_refuses_an_after_image_that_ready_did_not_prove`
- [x] Delivered passes from the main checkout on a look carried to the head → `tests/test_delivered_captures.py::test_delivered_passes_from_the_main_checkout_on_a_look_carried_to_the_head`
- [x] Delivered passes from the main checkout on the unchanged pair of ready → `tests/test_delivered_captures.py::test_delivered_passes_from_the_main_checkout_on_the_unchanged_pair_of_ready`
- [x] Delivered passes on a carried look that reads an image the PR does not attach → `tests/test_delivered_captures.py::test_delivered_passes_on_a_carried_look_that_reads_an_image_the_pr_does_not_attach`
- [x] A fast-forward merge keeps the route of a new capture at the merge commit → `tests/test_delivered_captures.py::test_a_fast_forward_merge_keeps_the_route_of_a_new_capture_at_the_merge_commit`
- [x] Ready keeps no capture copy when no visible change judged the pair → `tests/test_delivered_captures.py::test_ready_keeps_no_capture_copy_when_no_visible_change_judged_the_pair`
- [x] The merge commit route and the later base commit route are unchanged → `tests/test_merged_ui_route.py::test_delivered_passes_with_a_clean_capture_and_look_at_the_merge_commit`, `tests/test_merged_ui_route.py::test_delivered_passes_at_a_later_base_commit_when_the_merge_commit_has_a_true_finding`

## Baseline + execution

Result: Passed
Evidence: On `origin/develop` (`7cb1ba44d`), with the new tests copied in, three of the five new tests failed with the reported refusal ("matches no measured capture in .hard-eng/browser", and for the unchanged pair "has no measured record at 390 px"); the two refusal tests passed, since they guard what already refused.
Execution: One session, tests first.

## Risks + recovery

- The kept folder holds a copy of local records. A record can be written by hand, as in the checkout before; ship judges the copy by the same rules, so the trust does not change.
- The kept folders grow by one small folder of JSON records for each head that passes ready with a web screen. Nothing removes them, as nothing removes the look records beside them.
- After a merge, the unchanged pair is judged against `merge_base` of the head and the remote base, which can be the head itself when the PR carries no base sha. That is a different cause and is not changed here.

Recovery: revert the commit on `develop`. The old code ignores the kept folders.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Passed
Evidence: red first, as under Baseline. The open review round (`challenge`) made 7 points. Four are fixed, each with a test that failed on the code before it (`b76c45981`): the copy now holds the records of every image of the look record that the body holds; with a fast-forward merge the merge route judges the merge commit again from the checkout; the unchanged pair has one parser, and ready writes a copy only when a capture record was judged; the tests reuse the one `delivered` helper. Three are declined above. With the change, 324 of 324 tests pass in the ship and screen proof files: `tests/test_delivered_captures.py`, `tests/test_merged_ui_route.py`, `tests/test_ui_quality.py`, `tests/test_shipping_delivered.py`, `tests/test_shipping_ui_evidence.py`, `tests/test_capture_freshness.py`, `tests/test_gitlab_ship.py`, `tests/test_local_ui_proof.py`, `tests/test_delivered_design.py`, `tests/test_record_store_shared.py`, `tests/test_ui_capture_match.py`, `tests/test_look_carry.py`, `tests/test_look_stale.py`, `tests/test_shipping.py` and `tests/test_ship_routes.py`. `ruff check` and `pyrefly check .hooks tests` report no error. Reader check of the guide file (`.agents/skills/he-ship/references/checks.md`): a session that did not write it read the one new sentence with its list item. It read the sentence twice, because "the Git folder" and "keeps" were not clear, so the sentence now names the shared `.git` directory and says that ready saves a copy. It found no sentence that contradicts another. The closing round that followed could report only those seven points again. It reported one, the second selection of the unchanged pair, which is declined with a `Review declined:` line.
E2E: N/A — no interactive journey; the tests run `shipping.verify` against a fake forge in real git repositories with a linked worktree.
Real service: N/A — the change calls no outside service.
Retro: The proof of a stage lived in a per-worktree folder, while the next stage runs where the work ends, often in the main checkout. When a stage keeps a proof for a later stage, keep it where every checkout of the repository finds it, and test the later stage from another checkout after the first one is gone.

Delivery target: Merge
Delivery: Pending — quick, static and Complete checks, PR to `develop`, CI, then a release to `main`.
