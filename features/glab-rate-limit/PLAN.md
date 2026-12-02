# Let a GitLab ship run wait out a rate limit and read each upload once

Status: Complete

## Outcome + scope

A GitLab read that the forge refuses with a rate limit waits and reads again inside the same run. It waits the time that `glab` names (`retry after 17s`, `1m0s`); with no time it backs off. Each read has at most 5 tries and at most 300 seconds of waiting. At the bound the run fails with the forge's error and says how long it waited. One `ship --stage ready` run also makes fewer calls: one read for each upload where it made 2 or 3, and no second read of the project or of the changed files. Only reads wait and read again; a write (`glab mr merge`, `mr create`, `mr update`) is sent once. Every check of an upload still runs: it exists, it is an image or a video, it has content, and its bytes are the ones that are judged. Non-goals: a new option or mode, a change to the merge command, the GitHub reads, and the direct GitLab CI API path.

## Sources + coverage

Sources: the maintainer's brief in session, read in full. It reports a fault from an installed project on GitLab's free plan: `ship --stage ready` on a merge request with 27 After images in its body failed 10 times in a row over half an hour with `glab query failed: glab: rate limited by burst_traffic_per_user_free_plan, retry after 17s` (also `retry after 59s`). There were 2 to 5 minutes between the tries and no other `glab` process, so one run alone went over the burst limit.
Reviewer: N/A — one source, a single fault with a stated outcome.
Deliverables: None

- A rate-limited read waits the time that glab names and reads again: In scope — A rate-limited read waits the time glab gives and tries again
- An upload read that is rate limited waits and reads again: In scope — A rate-limited upload read waits and tries again
- A rate limit with no time backs off: In scope — A rate limit without a time backs off
- Tries and waiting are bounded; at the bound the run fails with the forge error and the wait: In scope — A rate limit that does not clear fails with the forge error and the wait
- Only rate limits are read again: In scope — A read refused for another reason is not tried again
- A write is never sent a second time: In scope — A rate-limited write is sent once
- One read for each upload, and no plain repeat of other reads, counted in a test: In scope — A ready run reads each upload once and the merge request no more than it needs
- Every check of an upload still runs: In scope — The one upload read still refuses a missing, wrong or empty upload

## Repository context

Owners:
- `.hooks/forge.py` owns the GitLab read primitives. `glab_read` is the one wait-and-retry. `glab_api` (every JSON and text read, through `glab_api_json` and `glab_api_items`) calls it.
- `.hooks/gitlab_tools.py` `glab_api_bytes` is the byte read for uploads. It cannot go through `shipping._run`, which reads text and is at the 1000-line cap, so it calls the same `glab_read` around its own `subprocess.run`.
- `.hooks/gitlab_ship.py` owns the GitLab ship checks: `check_gitlab_attachment`, `fetch_gitlab_pull`, `verify_gitlab`.
- `.hooks/ui_proof.py` `ui_evidence` judges ready and delivered for both forges and owns the `downloaded` store of After bytes.

Cause: no GitLab read waited or read again; one refusal ended the run. The only second try was by chance: a refused ranged upload read fell back to a plain read at once, which added a call in the burst without a wait. A ready run read each upload two or three times: a ranged GET in `check_gitlab_attachment`, a second full GET when the ranged one failed, and for each After image a third full GET in `download_gitlab_attachment`. With 8 reads at a time this was a burst of 81 to 135 upload reads for 27 Before and 27 After images, on top of the merge request reads. It also read the changed files twice (the MR text check and the file check) and the project twice (the final read of the merge request discards it).

Same cause: searched every forge read that a ship run makes. The GitHub attachment reads (`ui_proof.check_attachment`, `ui_proof.download`) have the same 2-to-3 read pattern through `gh`, and the direct GitLab CI API path (`forge._ci_api_request`) has no retry. Neither shares code with the GitLab `glab` path, and neither ran in the reported fault; see Decision.

Decision:
- One wait-and-retry, `forge.glab_read`, around the two read primitives. `forge.glab` itself has no retry, so the write commands that call it are sent once by construction.
- Detection: `rate limited` (the text `glab` 1.133 prints, `%s, retry after %s`) or `(HTTP 429)` (how `glab` renders an HTTP status, seen as `glab: 404 Not found (HTTP 404)` in the real run). A bare `429` is not matched, since paths such as `merge_requests/429` can appear in errors. The time is a Go duration (`17s`, `1m0s`, `1.5s`, `500ms`), at least 1 second. With no time: 10, 20, 40, 80 seconds.
- Bounds per read: 5 tries and 300 seconds of waiting. Four waits of the longest seen time (59 s) fit. A run-wide budget would need shared module state across the 8 worker threads of `parallel_map`, which a context variable does not reach. Under a lasting limit the run still ends, but only after every queued upload read reaches its own bound: `parallel_map` waits for all its reads before it raises the first error. That is about `ceil(uploads / 8) × 300` seconds at worst; the error names the wait of its own read.
- One read for each upload: `check_gitlab_attachment` makes one full GET with headers and returns the type and the bytes. The status, type (header, else first bytes), `Content-Length` and a new empty-body refusal all run on that reply. `_verify_gitlab_files` keeps the bytes, and `ui_evidence` takes them as `fetched` for the After images only, so the bytes judged are the bytes checked, and the digests that ready keeps stay the After images alone. `download_gitlab_attachment` and the GitLab branch of `ui_proof.download` had no caller left and are removed; a GitLab After image missing from `fetched` is a `KeyError`, not a quiet read.
- No plain repeats: `verify_gitlab` reads the changed files once, when the policy has UI paths or delivered has no plan (the same condition as before), and passes the list to the MR text check and the file check. A cache was tried and removed: the security check refuses an in-process cache. So the read now comes before the ready checks of state and text, and a failed read ends the run with its own error, where the MR text check listed it as one problem among the others. `pr-text` still reads the list itself. The final read of the merge request reuses the project that the first read got; `_pull_changed` never compared it. The final merge request, commits and base comparison reads stay: they check that nothing changed during the run.
- GitHub: `ui_proof.check_attachment` and `ui_proof.download` have the same 2-to-3 read pattern through `gh`, but they share no code with the GitLab path, and GitHub's limits are much higher. Left as is.
- The direct GitLab CI API path (`forge._ci_api_request`, used in CI when `glab` is missing) is a third read path with no retry. The reported fault does not run it. Left as is.

Single source: searched `.hooks/` for every caller of `glab`, `glab_api`, `glab_api_bytes` and `ui_proof.download`. Writes call `forge.glab` directly; reads use `glab_api` or `glab_api_bytes`.

Escaped bug: the fault is on `main`. The GitLab ship tests answered every read at once and never counted calls, so no test saw a refusal from a rate limit or the repeated reads. The new tests answer reads with the exact refusal text and pin the call count of a ready run with three Before and After pairs.

## Decisions + authorization

Blockers: None
Handoff: None
Authority: Explicit: the maintainer asked for this fix and its release in session.

## Acceptance + steps

- [x] A rate-limited read waits the time glab gives and tries again → `tests/test_glab_rate_limit.py::test_a_rate_limited_read_waits_the_time_glab_gives_and_tries_again`
- [x] A rate-limited upload read waits and tries again → `tests/test_glab_rate_limit.py::test_a_rate_limited_upload_read_waits_and_tries_again`
- [x] A rate limit without a time backs off → `tests/test_glab_rate_limit.py::test_a_rate_limit_without_a_time_backs_off`
- [x] A rate limit that does not clear fails with the forge error and the wait → `tests/test_glab_rate_limit.py::test_a_rate_limit_that_does_not_clear_fails_with_the_forge_error_and_the_wait`
- [x] A read refused for another reason is not tried again → `tests/test_glab_rate_limit.py::test_a_read_refused_for_another_reason_is_not_tried_again`
- [x] A rate-limited write is sent once → `tests/test_glab_rate_limit.py::test_a_rate_limited_write_is_sent_once`
- [x] The one upload read still refuses a missing, wrong or empty upload → `tests/test_glab_rate_limit.py::test_the_one_upload_read_still_refuses_a_missing_wrong_or_empty_upload`
- [x] A ready run reads each upload once and the merge request no more than it needs → `tests/test_glab_rate_limit.py::test_a_ready_run_reads_each_upload_once_and_the_merge_request_no_more_than_it_needs`
- [x] The GitLab ship lifecycle and upload checks are unchanged → `tests/test_gitlab_ship.py::test_gitlab_pr_text_update_pr_ci_usage_and_ui_attachments`, `tests/test_gitlab_ship.py::test_gitlab_ship_ready_merge_and_delivered_lifecycle`

## Baseline + execution

Result: Passed
Evidence: On `origin/develop` (`1ac50dedd`), with the new tests in place, the retry, backoff and bound tests failed with the reported refusal raised at the first read. The upload retry test failed on the returned type alone: the old fallback plain read took the second answer at once, with no wait. The ready-run test failed on the upload reads. That run of three Before and After pairs made 23 GitLab calls: 14 merge request reads and 9 upload reads. The write test and the test of a 404 passed, since they guard what already held. The upload refusal test came after; it guards the checks of the new single read.
Execution: One session, tests first.

## Risks + recovery

- Before images are now read in full, not as their first 64 bytes. That is more data for each run, but one call fewer, and calls are what the forge limits.
- A run under a lasting rate limit now takes up to about 5 minutes longer before it fails. The message says how long it waited.
- `fetched` holds the bytes of every upload in memory for the run, as `downloaded` already held the After bytes.

Recovery: revert the commit on `develop`. No stored state changes.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Passed
Evidence: red first, as under Baseline. With the change the same ready run makes 18 calls: 12 merge request reads and one read for each of the 6 uploads. For 27 Before and 27 After images that is 66 calls, down from 95 to 149. With the change, 384 of 384 tests pass in the ship, GitLab and screen proof files: `tests/test_glab_rate_limit.py`, `tests/test_gitlab_ship.py`, `tests/test_gitlab_ci.py`, `tests/test_gitlab_merge_guard.py`, `tests/test_delivered_captures.py`, `tests/test_merged_ui_route.py`, `tests/test_ui_quality.py`, `tests/test_shipping_delivered.py`, `tests/test_shipping_ui_evidence.py`, `tests/test_capture_freshness.py`, `tests/test_local_ui_proof.py`, `tests/test_delivered_design.py`, `tests/test_record_store_shared.py`, `tests/test_ui_capture_match.py`, `tests/test_look_carry.py`, `tests/test_look_stale.py`, `tests/test_shipping.py` and `tests/test_ship_routes.py`. `ruff check .hooks tests` and `pyrefly check .hooks tests` report no error. The static check first refused a `functools.cache` on the changed files (no in-process cache); the one plain read under Decision replaced it. Not checked: GitLab delivered with uploads, where `fetched` reaches `merged_problem`; no test runs it.
E2E: N/A — no interactive journey; the tests run `shipping.verify` against a fake forge in a real git repository.
Real service: Passed — GitLab.com, read-only, public data, through the real `glab` 1.133 with no sign-in: the changed code read a public project's merged merge request, its project, its commits, the same merge request again with the project reused, its diffs, and one image upload from its body (7 calls). The merge request fields that the code reads (`state`, `draft`, `sha`, `source_branch`, `target_branch`, `source_project_id`, `target_project_id`, `detailed_merge_status`, `has_conflicts`, `merge_commit_sha`, `merged_at`, `diff_refs.base_sha`, `description`) had the types of the fake. The upload reply was `HTTP/2.0 200 OK` with `Content-Type: application/octet-stream` and a `Content-Length` equal to the body; the code found PNG from the first bytes. The new fakes said `image/png` and were corrected to the real reply. One read of a missing merge request returned `glab: 404 Not found (HTTP 404)` and was not read again. Handled refusal not caused: the rate limit, because the rule forbids causing one; the fakes use the exact refusal text from the report.
Retro: Each read of a run counts against the forge's burst limit, and a check that reads an upload once to judge it and again to keep it doubles the count. Read each remote thing once per run, keep the bytes for the next step, and pin the call count of a run in a test.

Delivery target: Merge
Delivery: Pending — quick, static and Complete checks, PR to `develop`, CI, then a release to `main`.
