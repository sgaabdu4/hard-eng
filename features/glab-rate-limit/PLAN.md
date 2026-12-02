# Let a GitLab ship run wait out a rate limit and read each After image once

Status: Complete

## Outcome + scope

A GitLab read that the forge refuses with a rate limit waits and reads again inside the same run. It waits the time that `glab` names (`retry after 17s`, `1m0s`); with no time it backs off. Each read has at most 5 tries and at most 300 seconds of waiting. Once one read gives up, no other read of the run waits again. At the bound the run fails with the forge's error and says how long it waited. One `ship --stage ready` run also makes fewer calls: one read for each After upload where it made 2 or 3, and no second read of the project or of the changed files. Before uploads keep the short ranged read. Only reads wait and read again; a write (`glab mr merge`, `mr create`, `mr update`) is sent once. Every check of an upload still runs: it exists, it is an image or a video, it has content, and its bytes are the ones that are judged. Non-goals: a new option or mode, a change to the merge command, the GitHub reads, and the direct GitLab CI API path.

## Sources + coverage

Sources: the maintainer's brief in session, read in full. It reports a fault from an installed project on GitLab's free plan: `ship --stage ready` on a merge request with 27 After images in its body failed 10 times in a row over half an hour with `glab query failed: glab: rate limited by burst_traffic_per_user_free_plan, retry after 17s` (also `retry after 59s`). There were 2 to 5 minutes between the tries and no other `glab` process, so one run alone went over the burst limit.
Reviewer: N/A — one source, a single fault with a stated outcome.
Deliverables: None

- A rate-limited read waits the time that glab names and reads again: In scope — A rate-limited read waits the time glab gives and tries again
- An upload read that is rate limited waits and reads again: In scope — A rate-limited upload read waits and tries again
- A rate limit with no time backs off: In scope — A rate limit without a time backs off
- Tries and waiting are bounded; at the bound the run fails with the forge error and the wait: In scope — A rate limit that does not clear fails with the forge error and the wait
- The bound holds for a run, not only for one read: In scope — Once one read gives up, no other read of the run waits
- Only rate limits are read again: In scope — A read refused for another reason is not tried again
- A write is never sent a second time: In scope — A rate-limited write is sent once
- One read for each After image, judged on its own bytes, and no plain repeat of other reads, counted in a test: In scope — A ready run reads each After image once and judges those bytes
- Review point: a draft or a refused request makes no read of the changed files: In scope — A draft is refused before the changed files are read
- Every check of an upload still runs: In scope — An upload read still refuses a missing, wrong or empty upload

## Repository context

Owners:
- `.hooks/forge.py` owns the GitLab read primitives. `glab_read` is the one wait-and-retry. `glab_api` (every JSON and text read, through `glab_api_json` and `glab_api_items`) calls it.
- `.hooks/gitlab_tools.py` `glab_api_bytes` is the byte read for uploads. It cannot go through `shipping._run`, which reads text and is at the 1000-line cap, so it calls the same `glab_read` around its own `subprocess.run`.
- `.hooks/gitlab_ship.py` owns the GitLab ship checks: `check_gitlab_attachment`, `fetch_gitlab_pull`, `verify_gitlab`.
- `.hooks/ui_proof.py` `ui_evidence` judges ready and delivered for both forges and owns the `downloaded` store of After bytes.

Cause: no GitLab read waited or read again; one refusal ended the run. The only second try was by chance: a refused ranged upload read fell back to a plain read at once, which added a call in the burst without a wait. A ready run read each upload with a ranged GET in `check_gitlab_attachment`, and again with a full GET when the ranged one failed: one or two reads. Each After image then had one more full GET in `download_gitlab_attachment`: two or three reads. With 8 reads at a time this was a burst of 81 to 135 upload reads for 27 Before and 27 After images, on top of the merge request reads. It also read the changed files twice (the MR text check and the file check) and the project twice (the final read of the merge request discards it).

Same cause: searched every forge read that a ship run makes. The GitHub attachment reads (`ui_proof.check_attachment`, `ui_proof.download`) have the same 2-to-3 read pattern through `gh`, and the direct GitLab CI API path (`forge._ci_api_request`) has no retry. Neither shares code with the GitLab `glab` path, and neither ran in the reported fault; see Decision.

Decision:
- One wait-and-retry, `forge.glab_read`, around the two read primitives. `forge.glab` itself has no retry, so the write commands that call it are sent once by construction.
- Detection: `rate limited` or `(HTTP 429)`, both from the real `glab` 1.133 (see Real service). For a 429 it prints `glab: 429 Too Many Requests (HTTP 429)`, then, when the reply names a time, `glab: rate limited by <name>, retry after <time>` (without `by <name>` when no limit name is sent). The code reads the last line. A bare `429` is not matched, since paths such as `merge_requests/429` can appear in errors. The time is a Go duration (`17s`, `1m0s`, `1.5s`, `500ms`), at least 1 second. With no time: 10, 20, 40, 80 seconds.
- Bounds: 5 tries and 300 seconds of waiting for each read. Four waits of the longest seen time (59 s) fit. Once one read gives up at its bound, the process keeps its error (`forge._GIVEN_UP`), and every later refusal of any read fails at once with that error, with no new wait. So a run under a lasting limit waits at most about 300 seconds plus one wait of a read that was already sleeping, whatever the number of uploads; the queued reads of `parallel_map` fail on their first refusal.
- One read for each After image: `ui_evidence` takes a `fetch` read for the second half of the attachments (the After list). It keeps the bytes only for an image; they are the bytes that are checked and judged, and the digests that ready keeps stay the After images alone. Before uploads keep the released ranged read (first 64 bytes, 30 s, one call when it works, a plain read when it fails), and their bytes are not kept. The status, type (header, else first bytes), `Content-Length` and a new empty-body refusal run on every reply. `download_gitlab_attachment` and the GitLab branch of `ui_proof.download` had no caller left and are removed; a GitLab After image missing from the fetched bytes is a `KeyError`, not a quiet read.
- An After video is read in full once (120 s), as its type is not known before its read. The released code read it with the ranged read, also once. Its bytes are not kept.
- No plain repeats: the ready checks of state and identity run first, then `_gitlab_ready_state` reads the changed files once when the policy has UI paths and passes the list to the MR text check and returns it for the file check. Delivered reads it in the file check, as before. A cache was tried and removed: the security check refuses an in-process cache. A failed read now ends the run with its own error, where the MR text check listed it as one problem among the others. `pr-text` still reads the list itself. The final read of the merge request reuses the project that the first read got; `_pull_changed` never compared it. The final merge request, commits and base comparison reads stay: they check that nothing changed during the run.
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
- [x] Once one read gives up, no other read of the run waits → `tests/test_glab_rate_limit.py::test_once_one_read_gives_up_no_other_read_of_the_run_waits`
- [x] A read refused for another reason is not tried again → `tests/test_glab_rate_limit.py::test_a_read_refused_for_another_reason_is_not_tried_again`
- [x] A rate-limited write is sent once → `tests/test_glab_rate_limit.py::test_a_rate_limited_write_is_sent_once`
- [x] An upload read still refuses a missing, wrong or empty upload → `tests/test_glab_rate_limit.py::test_an_upload_read_still_refuses_a_missing_wrong_or_empty_upload`
- [x] A ready run reads each After image once and judges those bytes → `tests/test_glab_rate_limit.py::test_a_ready_run_reads_each_after_image_once_and_judges_those_bytes`
- [x] A draft is refused before the changed files are read → `tests/test_glab_rate_limit.py::test_a_draft_is_refused_before_the_changed_files_are_read`
- [x] The GitLab ship lifecycle and upload checks are unchanged → `tests/test_gitlab_ship.py::test_gitlab_pr_text_update_pr_ci_usage_and_ui_attachments`, `tests/test_gitlab_ship.py::test_gitlab_ship_ready_merge_and_delivered_lifecycle`

## Baseline + execution

Result: Passed
Evidence: On `origin/develop` (`1ac50dedd`), with the new tests in place, the retry, backoff and bound tests failed with the reported refusal raised at the first read. The upload retry test failed on the returned type alone: the old fallback plain read took the second answer at once, with no wait. The ready-run test failed on the upload reads. That run of three Before and After pairs made 23 GitLab calls: 14 merge request reads and 9 upload reads. The write test and the test of a 404 passed, since they guard what already held. The upload refusal test came after; it guards the checks that every upload read keeps.
Execution: One session, tests first.

## Risks + recovery

- A run under a lasting rate limit now waits up to about 5 minutes, plus at most one more wait of a read that was already sleeping, before it fails. The message says how long the first read that gave up waited.
- The give-up state lives for the process. A process that ships again after a give-up fails on the first refusal, with no wait. A `ship` command is one process for one run, so this holds one run.
- The After image bytes are in memory from their read to the end of the judgment, as `downloaded` held them before. Before images and videos keep no bytes.

Recovery: revert the commit on `develop`. No stored state changes.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Passed
Evidence: red first, as under Baseline. With the change the same ready run makes 18 calls: 12 merge request reads, one ranged read for each of the 3 Before images and one full read for each of the 3 After images. For 27 Before and 27 After images that is 66 calls when every ranged read works and at most 93 when each one falls back, down from 95 to 149. The call is saved on each After image (and the two repeated merge request reads), nowhere else. The open review round (`challenge`) made 9 points; all are fixed, each with a test that failed on the code before it, or a mutation that the test now catches: the stand-ins print the two lines that the real `glab` prints for a 429, proved against a local server (see Real service); the bound test pins 5 tries and adds refusals that cross 300 seconds first (it fails with the guard removed or with 6 tries); the backoff test asserts 10, 20, 40 and 80 seconds (it fails on a constant wait); the ready test gives each After image its own bytes and asserts that the judge gets exactly them, in order (it fails when the judge is skipped or gets other bytes); a draft is refused before the changed files are read; Before uploads keep the ranged read and keep no bytes; the shared upload fake lost its reply without headers, which no caller used; once one read gives up, no other read of the run waits (`test_once_one_read_gives_up_no_other_read_of_the_run_waits`: 236 seconds in all for three reads, not 708); the plan's counts and risk text are corrected. With the change, 387 of 387 tests pass in the ship, GitLab and screen proof files: `tests/test_glab_rate_limit.py`, `tests/test_gitlab_ship.py`, `tests/test_gitlab_ci.py`, `tests/test_gitlab_merge_guard.py`, `tests/test_delivered_captures.py`, `tests/test_merged_ui_route.py`, `tests/test_ui_quality.py`, `tests/test_shipping_delivered.py`, `tests/test_shipping_ui_evidence.py`, `tests/test_capture_freshness.py`, `tests/test_local_ui_proof.py`, `tests/test_delivered_design.py`, `tests/test_record_store_shared.py`, `tests/test_ui_capture_match.py`, `tests/test_look_carry.py`, `tests/test_look_stale.py`, `tests/test_shipping.py` and `tests/test_ship_routes.py`. `ruff check .hooks tests` and `pyrefly check .hooks tests` report no error. The static check first refused a `functools.cache` on the changed files (no in-process cache); the one plain read under Decision replaced it. Not checked: GitLab delivered with uploads, where `fetched` reaches `merged_problem`; no test runs it.
E2E: N/A — no interactive journey; the tests run `shipping.verify` against a fake forge in a real git repository.
Real service: Passed — GitLab.com, read-only, public data, through the real `glab` 1.133 with no sign-in: the changed code read a public project's merged merge request, its project, its commits, the same merge request again with the project reused, its diffs, and one image upload from its body (7 calls). The merge request fields that the code reads (`state`, `draft`, `sha`, `source_branch`, `target_branch`, `source_project_id`, `target_project_id`, `detailed_merge_status`, `has_conflicts`, `merge_commit_sha`, `merged_at`, `diff_refs.base_sha`, `description`) had the types of the fake. The upload reply was `HTTP/2.0 200 OK` with `Content-Type: application/octet-stream` and a `Content-Length` equal to the body; the code found PNG from the first bytes. The new fakes said `image/png` and were corrected to the real reply. One read of a missing merge request returned `glab: 404 Not found (HTTP 404)` and was not read again. Handled refusal not caused on GitLab.com: the rate limit, because the rule forbids causing one. Instead the real `glab` 1.133 ran against a local HTTP server that answers 429, with a throwaway `glab` config (`GLAB_CONFIG_DIR`, `api_protocol http`, a dummy token). With `Retry-After: 2` it printed `glab: 429 Too Many Requests (HTTP 429)` then `glab: rate limited, retry after 2s`; with `Retry-After: 1` and `RateLimit-Name: burst_traffic_per_user_free_plan` the second line was `glab: rate limited by burst_traffic_per_user_free_plan, retry after 1s`, the text of the report; with no time it printed only `glab: 429 Too Many Requests (HTTP 429)`. `glab` itself sent one request each time and did not retry. The matcher already agreed; the stand-ins now print both real lines. Through the changed code and the real `glab`: two named refusals then a reply waited 1 and 1 seconds and returned the project (3 requests); one refusal with no time waited 10 seconds and returned it (2 requests); a refusal that never cleared made 5 requests, waited 1, 1, 1 and 1 seconds and failed with `glab query failed: glab: rate limited by burst_traffic_per_user_free_plan, retry after 1s; waited 4 seconds over 5 tries`.
Retro: Each read of a run counts against the forge's burst limit, and a check that reads an upload once to judge it and again to keep it doubles the count. Read each remote thing once per run, keep the bytes for the next step, and pin the call count of a run in a test.

Delivery target: Merge
Delivery: Pending — quick, static and Complete checks, PR to `develop`, CI, then a release to `main`.
