# A merge that lands while its command fails is proved, and a rate limit is waited out

Status: Complete

## Outcome + scope

`ship --stage merge` no longer reports a merge that went through as failed. When the merge command fails on a rate limit, ship waits and sends it again, at most four times in all. Before each new try it reads the request, so it never sends a second merge for one that landed. When the request is merged at the reviewed head, in the same run or in a new run of `ship --stage merge`, ship goes on to the full delivered proof. Non-goals: a new option or mode; a retry of the join merge; a retry of a read; a change of what the ready or delivered proof checks.

## Sources + coverage

Sources: N/A — the request is the only source: the maintainer gave the fault from an installed project on GitLab in session. A merge command there failed with `glab: rate limited by burst_traffic_per_user_free_plan`, one try merged the request, and the next `ship --stage merge` failed with "MR must be open and ready for review".
Deliverables: None

## Repository context

Owners:
- `.hooks/merge_landing.py` (new) owns the merge send for both forges. `request` parses the URL once and gives a read of the state and head of the request alone. `send_merge` waits out a rate limit and reads the request after each failure. `judge` decides whether the request is merged at the reviewed head. `prove_merged` runs the delivered proof after a merge. `merged_before` proves a merge that landed before this run.
- `.hooks/shipping.py` owns `NotOpen`, the refusal of a request that is not open, and `require_open`, which both ready proofs call. `NotOpen` keeps the request that the ready proof read, so a new run reads it no second time. It lives beside `ShippingError`, so `merge_landing` imports from `shipping` and nothing imports back.
- `.hooks/forge.py::gitlab_mr` is the one read of a GitLab merge request alone. `fetch_gitlab_pull` and the read after a failed merge use it.
- `.hooks/merge_landing.py::merge_gitlab` and `.hooks/ship_actions.py::merge` build the merge command and pass it to `send_merge`. `merge_gitlab` moved from `gitlab_ship.py` in its own commit and takes the GitLab verifier from `ship_actions`, so `gitlab_ship` imports nothing of `merge_landing` and `merge_landing` imports no GitLab module.
- `.hooks/ship_actions.py::run` runs the proof of its stage through `merge_landing.stage_proof`. When the ready proof raises `NotOpen` at stage merge for a request that is not open, `stage_proof` calls `merged_before`. An open draft keeps the ordinary refusal before any step of the recovery. Any other refusal stands as before and makes no read.
- `.hooks/review_bypass.py::Noted` adds the branch rule note to a refusal. It now adds the note to the refusal it caught, so the refusal keeps its type and the request it holds.
- `.hooks/ship_scope.py` now owns `_ui_evidence`, its only caller's helper, moved from `shipping.py` in its own commit to keep `shipping.py` under 1000 lines.

Same cause: the merge command had one try, and its error was taken as the answer. A command can fail after the forge did the merge: here a rate limit hit `glab` during the merge. The next run then ran the ready proof, which requires an open request, so a merged request could only be refused. The GitHub path has the same shape and the same cause: `ship_actions.merge` sent `gh pr merge` once, and `shipping._ready_state` refuses a merged PR with "PR must be open and ready for review". Both paths share `ship_actions.run` and now share `merge_landing`, so the fix is in that shared code. The join merge is not wrapped, and a new run does not prove it: its error can say that the branch protection was not put back, and a retry or a landed check there would hide that.

Single source: the rate limit text, the waits and the post-merge messages live only in `.hooks/merge_landing.py`. The two copies of the post-merge proof, in `merge_gitlab` and in `ship_actions.merge`, are merged into `prove_merged`. The two copies of the open check, in `_gitlab_ready_state` and `shipping._ready_state`, are merged into `shipping.require_open`. The two copies of the PR delivery refusal, in `merge_gitlab` and `ship_actions.merge`, are merged into `authorize_merge`, which the new run uses too. The GitLab read of the merge request alone was written inside `fetch_gitlab_pull`; it is now `forge.gitlab_mr`. Searched for a wait helper to reuse: `.hooks/polling.py` is the hook that refuses foreground polling, not a helper; `.hooks/gitlab_tools.py` and `.hooks/forge.py` have none; `.hooks/shipping.py::wait_for_delivered_checks` waits only on a pending check; `.hooks/join_merge.py::_restore` and `.hooks/ci_usage.py::reused_pull_request` each have a loop written around their own call, with their own error text and no read between tries, so neither is a helper that the merge can call.

Escaped bug: the fault is on `main`. The merge tests used a stand-in `glab` and `gh` that always merged and always succeeded, so no test had a merge command that failed after the forge merged, and no test ran `ship --stage merge` on a merged request. The new tests give the stand-in a merge that lands and then fails, a rate limit, and a merged request at a new run.

## Decisions + authorization

Blockers: None
Handoff: None
Authority: Explicit: the maintainer asked for this fix and its release in session.
Decisions:

1. A rate limit is an error text that holds "rate limit" or "too many requests", in any letter case. Waits are 15, 30 and 60 seconds, so four tries and at most 105 seconds of waits. Before a new try, the wait comes before the read, since a read right after a rate limit can meet the same limit. After the last try there is no wait, and a failed read there fails the merge.
2. After any failure of the merge command, ship reads the request once. Merged at the reviewed head: the merge is done. Merged at another head, or closed with no merge: refused with that message. Still open: the error stands, or ship waits and tries again on a rate limit. A failed read fails the merge with both errors.
3. A new run proves a landed merge only when `ship ready` passed at that head: the record that `ship ready` leaves for the merge hook must say passed at the head of the request, and the local head must be the same. Without that record, a merge by hand at that head would print `PASS ship merge` with no ready proof behind it.
4. A new run keeps the ordinary refusal when that record names the join method, and refuses with "The plan authorizes PR delivery, not merging" when it names PR delivery.
5. After a failed merge command, the read takes only the merge request (GitLab) or the pull request (GitHub), one call. A failed delivery proof says "The forge shows the merge at the reviewed head" when the read or the ready proof showed the merge, and "Merge command succeeded" when the command did.

Review declined: .hooks/merge_landing.py:73 .hooks/ship_actions.py:897 a new try after a rate limit sends the reviewed head again without a new ready proof :: remote: it needs another merge into the base, or a new run of a required check, inside the 105 seconds that the waits can take, right after the ready proof passed. The merge command still pins the reviewed head, and the forge still applies its own protection to the new try. A ready proof before each try would send many more calls into the same rate limit.

Review declined: .hooks/ship_actions.py:905 after a failed merge and a failed read, the rebase check can replace the error :: remote: it needs the merge, the read after it and one more read to fail in a row. The run fails in each case and prints an error of the forge.

Review declined: features/gitlab-merged-retry/PLAN.md:71 the plan records a skipped real merge that the session chose :: the rule says to ask the user, and the user was asked: the maintainer was shown the three options and answered "you choose". That answer is the maintainer's decision to leave the choice to the session, and the plan records it with those words. The changed reads ran for real on both forges.

## Acceptance + steps

- [x] A merge that lands while its command fails is proved, with one merge call → `tests/test_merge_landing.py::test_a_merge_that_lands_while_its_command_fails_is_proved_without_a_second_merge`
- [x] A rate limit is waited out and the merge is sent again, at most four times, with 15, 30 and 60 seconds of waits → `tests/test_merge_landing.py::test_a_rate_limit_waits_and_tries_the_merge_again_a_bounded_number_of_times`
- [x] A new run of `ship --stage merge` proves a merge that landed at the reviewed head and sends no merge → `tests/test_merge_landing.py::test_a_new_merge_run_proves_a_merge_that_landed_at_the_reviewed_head`
- [x] A new run makes no read of its own: it uses the request that the ready proof read, and a URL with a trailing slash works → `tests/test_merge_landing.py::test_a_new_merge_run_proves_a_merge_that_landed_at_the_reviewed_head`
- [x] A request merged at another head or closed with no merge is still refused; a join keeps the ordinary refusal; a plan with PR delivery is refused; no merge is sent → `tests/test_merge_landing.py::test_a_merge_run_still_refuses_a_request_that_ship_did_not_review`
- [x] A merged request with no passed `ship ready` at its head is refused, and the step that the refusal names proves delivery → `tests/test_merge_landing.py::test_a_merge_with_no_ready_record_is_refused_and_its_named_step_proves_delivery`
- [x] An open draft gets the ordinary refusal with no extra read → `tests/test_merge_landing.py::test_an_open_draft_gets_the_ready_refusal_with_no_extra_read`
- [x] A failed delivery after a merge that the forge shows says that the forge shows it, not that the command succeeded → `tests/test_merge_landing.py::test_a_failed_delivery_after_a_confirmed_merge_says_the_forge_shows_the_merge`
- [x] A failed merge of a request that stays open, or that cannot be read, still fails after one merge call → `tests/test_merge_landing.py::test_a_failed_merge_of_a_request_that_stays_open_or_cannot_be_read_still_fails`
- [x] GitHub waits out a rate limit, and a new run proves a merge that landed, through the real GitHub verifier with stand-in replies → `tests/test_merge_landing.py::test_github_waits_out_a_rate_limit_and_a_new_run_proves_a_landed_merge`

## Baseline + execution

Result: Passed
Evidence: On `origin/develop` (`7cb1ba44d`), the first version of `tests/test_merge_landing.py` ran in this checkout before any code change, with `time.sleep` and `shipping._pull` replaced in the tests: 9 of 11 failed (one merge call where four were due, no wait, and "MR must be open and ready for review" on a new run), and the 2 cases of a request that stays open or cannot be read passed, as they guard the strict side. After the review round, the final test file ran against the code of `7cb1ba44d` (its `.hooks` and `pyproject.toml` put back from that commit in this checkout, then restored): 12 of 16 failed, and the 4 that guard the strict side passed: a join keeps the ordinary refusal, an open draft makes no extra read, and the two cases of a merge that fails on an open or unreadable request.
Execution: One session, tests first.

## Risks + recovery

- A forge can name a rate limit in words that the pattern does not hold. Then the merge has one try, as before, and the read after it still finds a merge that landed.
- A wait of up to 105 seconds holds the merge step. The ship step already waits longer for base checks.
- The read after a failure is one call to the forge: the merge request alone, or the pull request. When that call fails too, the merge fails with both errors, and the next run of `ship --stage merge` uses the read of its own ready proof.
- A join merge that fails is not read again in the same run, and a new run keeps the ordinary refusal for it. A join that landed while the protection was not put back keeps failing on each rerun of `ship --stage merge`. The error of the failed run names the protection body to put back by hand.

Recovery: revert the commit on `develop`. No stored state changes.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Passed
Evidence: Red first: 9 of the 11 first cases failed on the released code, and 12 of the 16 final cases (see Baseline). With the change the 16 pass, and the ship, merge and shipping tests pass with them, 734 of 734 (`tests/test_merge_landing.py`, `tests/test_gitlab_ship.py`, `tests/test_ship_actions.py`, `tests/test_shipping.py`, `tests/test_shipping_delivered.py`, `tests/test_join_merge.py`, `tests/test_merge_refusal.py`, `tests/test_ship_routes.py`, `tests/test_ship_review_findings.py`, `tests/test_merged_ui_route.py`, `tests/test_shipped_shapes.py`, `tests/test_gitlab_merge_guard.py`, `tests/test_ship_commits.py`, `tests/test_shipping_plan.py`, `tests/test_shipping_ui_evidence.py`, `tests/test_ci_speed.py`). The 734 ran on the final code; the type check has 0 errors. `tests/test_join_merge.py::test_a_join_that_fails_ship_verification_makes_no_github_call` holds: a ready refusal that is not about an open request makes no read. The one open review round (`challenge` at `a61d2b7d5`) made 13 points. Fixed: a join and a plan with PR delivery no longer take the new-run path; the request id comes from the URL parsers; a new run uses the ready read and makes no second read, and an open draft makes no extra read; the read after a failed merge takes the request alone; the wording after a merge that the forge shows; no module imports back from `merge_landing`; the GitHub test runs the real verifier, and that found that the branch rule note rebuilt the refusal and lost its type, which is fixed too; the refusal step `ship --stage delivered` is taken in its test. Declined: two points, with their reasons under Decisions. The point on the `Real service:` line is with the maintainer. The closing round that followed could report only the 13 points of the open round again. It reported three. Two are fixed: the import loop through `shipping`, `gitlab_ship` and `merge_landing` (the move of `merge_gitlab`), and the local step for an open draft (`test_an_open_draft_gets_the_ready_refusal_with_no_extra_read` now fails when the recovery starts). The real merge run is declined with its `Review declined:` line.

Review declined: .hooks/merge_landing.py:10 merge_landing lies on an import loop from shipping through ship_scope and ship_actions :: that loop is older than this change: on the base, shipping imports ship_scope and ship_scope imports ship_actions inside functions, and ship_actions imports shipping at its top. merge_landing is imported only by ship_actions and imports shipping, so it lies on that old edge and closes no loop of its own. The loop that this change did add, through gitlab_ship, is removed. To break the old loop means to change the old imports of shipping, which is a wider change than this fault needs, and the dependency check of the static gate passes.
E2E: N/A — no interactive journey; the tests run the ship commands with a stand-in for `glab` and `gh`.
Real service: N/A — user, in session on 2026-12-02: the maintainer was shown three options (skip the real merge, merge on throwaway projects, or leave the fix out) and left the choice to the session with "you choose". The session skipped the real merge, because the merge request that ship sends is unchanged and a rate limit must not be caused on purpose. What did run for real, read only, on public requests through the real `glab` 1.133.0 and `gh`: the final read and judgement (`request(...).read` and `judge`). On gitlab.com, a merged MR of a public project read as merged at its head and was judged True, and at another head it was refused with "MR was merged at …, not at the reviewed head …"; an open MR was judged False; an MR closed with no merge was refused with "MR was closed without merge". On github.com, merged PR 846 of this repository was judged True at its head and refused at another head. Fields that the code reads, against the stand-in: GitLab `state` is `merged`, `opened` or `closed`, and `sha` stays the source head after the merge, as in the stand-in; GitHub gave merged true and the head of the PR, as the stand-in does. Not caused: the rate limit; the stand-in uses the error text from the installed project.
Retro: A command that changes state on a remote service can fail after the change was made. Its error tells what the client saw, not what the service did. When a step sends such a command, read the state after a failure before you report it, and test with a stand-in that changes state and then fails.

Delivery target: Merge
Delivery: Pending — quick, static and Complete checks, PR to `develop`, CI, then a release to `main`.
