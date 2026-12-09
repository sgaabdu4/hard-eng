# Review and scan faults, batch R1

Status: Draft
Hotfix: "fix all issues" — the person, standing request for the 2-day fault push, covering #940, #955, #1004, #1012 and #1014
Follow-up: None

## Outcome + scope

Five faults of the review step and the scans. After this work: a same-agent review of a big change is labelled with its model and counts for its own run only (#940); a clean review carries over a rebase only on a proven same patch and no changed PR file (#955); a reviewer that hangs with no output moves on as a quota failure (#1004); the JSON column Semgrep rule stops flagging reads of sign-in token claims and still flags a stored column read through a renamed function (#1012); bloat-audit resolves `@/` imports from the importing file's package (#1014). Non-goals: any change to the reviewer order, to the quota handling that exists, or to a file in `capture_fresh.TAKING_FILES`.
Journeys: N/A — no product user journey; these are agent tool commands and a gate scan.

## Sources + coverage

Sources: hard-eng issues #940 (with the maintainer comment of 2026-12-09), #955, #1004, #1012 and #1014, read in full; the task owner's message 1 (the brief) and message 2 (start with planning only), read in full
Reviewer: Pending
Deliverables: None

- #940 same-agent fallback on a big change is carried as clean with no label: In scope — a big change with a same-agent fallback is labelled with its model and never carried
- #940 maintainer item 1, reviewer order and quota handling stay: In scope — a test shows the reviewer order is unchanged
- #940 maintainer items 2 and 3, the label names the model in challenge, push and ship output; a big change's same-model result counts for its run only, and the next run tries the other agents first: In scope — label in `reviewed_by` and `announce`; no carry in `carry_to`, `clean_start` and `_settled_in_code`; a rerun at the same head ignores such a record
- #940 maintainer item 4, a small change keeps today's behaviour with the label: In scope — near-miss row
- #940 "Ship puts the same words in the PR body": Later — wave 3 ship batch, which owns the `ship_*` files; the label sits in `shipping_note` through `challenge.same_model_text`, which that batch reuses; authority: task owner, message 4
- #955 carry only on the same patch IDs and no changed PR file: In scope — already built on develop: a blob-identical rebase over a disjoint base (`challenge_carry._base_carry_reason`) and plan-only commits carry; two new tests prove it with no code change
- #955 near misses: a base commit touches a PR file, a patch changes in the rebase, a conflict was resolved: In scope — one red row each way
- #1004 hung reviewer out of quota counts as a quota failure and moves on, within a time limit: In scope — `challenge.review` and `failure_kind`
- #1004 never count a hung reviewer as clean: In scope — outcome stays `not done`
- #1012 rule keeps catching the real case after a rename, and stops flagging sign-in token claim reads: In scope — one `ruleid` and one `ok` row in the performance fixture
- #1014 `@/` resolves from the importing file's package root before the repo root: In scope — `bloat_audit._resolve_js_spec`
- Task owner's brief, work counts head against base inside the real `check` scopes: In scope — Verification
- Task owner's brief, size check before code: In scope — reported to the task owner with this plan
- Task owner message 3, "#955: red test first. If no case fails on develop, record the issue as already built, with the test that proves it, and change no code.": In scope — two tests in `tests/test_challenge_carry.py` pass on develop with no code change
- Task owner message 3, "#940: the label in `shipping_note` is enough if ship prints that note in the PR body today. Prove it with a test on the printed text, without changing ship_* files. If ship does not print it there, stop and tell me.": Proposal — ship prints the note to the terminal only (`ship_actions.pass_review`), not into the PR body; reported to the task owner, who answered in message 4; yes — task owner, message 4
- Task owner message 3, "#1004: measure first with a fake reviewer that prints a quota line and then hangs.": In scope — measured on develop: the round is held for the whole limit and recorded as a timeout, not a quota failure (`tests/test_challenge_quiet.py` red run)
- Task owner message 3, "If reading output as it grows costs more work in the normal path (process starts, threads, calls), count it head against base and report it before you commit.": In scope — counts in the Proposal row below, sent to the task owner before the commit
- Task owner message 3, "The baseline run can go now, focused on the challenge, carry, Semgrep and bloat-audit tests.": In scope — Baseline + execution
- Task owner message 4, "Keep the fail-closed behaviour for languages with no import reader; it is the safe side. Record it as a limit row.": In scope — limit row below
- Task owner message 4, "Leave the PR-body words out of this branch, and record that part as moved to the wave 3 ship batch, which owns the ship_* files.": Later — wave 3 ship batch; the PR body words are not in this branch. Authority: task owner, message 4
- Task owner message 4, "Make the label text one exported constant or function, so the ship batch can reuse it without copying the words.": In scope — `challenge.same_model_text`
- Task owner message 5, "Record it in a Proposal row with your counts. Answer: yes, under \"common rules, 9 Dec\".": In scope — Proposal row below
- Task owner message 5, "do not match a bare quota word. Reuse the exact forms the existing classifier uses for a finished reviewer's quota failure, one shared source, not a copy.": In scope — `QUOTA_WORDS` is `FAILURE_WORDS[0][1]`, the list `failure_kind` reads
- Task owner message 6, "Stop only when the last error-output line starts with \"error\" and holds a word from the shared FAILURE_WORDS, followed by 60 s of quiet.": In scope — `challenge.QuietQuota`
- #1004 stop on a quota word with 60 s of quiet, counts of the watch: Proposal — `run_in_group` reads output in 5 s slices only for a challenge reviewer. Develop against head, one stand-in reviewer printing 1 KB twice a second for 30 s, two runs each: process starts 1 and 1; threads 0 and 0; new imports, file opens and regex compiles 0; calls 1016 and 1351 (+335 for 6 ticks); CPU 0.0051 and 0.0053 s against 0.0058 and 0.0057 s; yes — task owner, message 5, "under \"common rules, 9 Dec\""
- Limit, #1004: an echoed last line that starts with "error" and holds a quota word, followed by 60 s of quiet, stops a reviewer: Later — accepted gap, task owner, message 6
- Limit, #1004: the out-of-quota forms of Claude and agy are not measured; those reviewers keep the 1800 s limit as their backstop, as before: Later — task owner, message 6
- Review decline, `.hooks/challenge_host.py:278` (closing round): send a later request of a host session to `--local` instead of another host session: Later — not built, since it needs a new mode; accepted as declined by the task owner, message 8
- Limit, #955: a PR or base change in a language with no import reader (for example Go, Swift, SQL, YAML) does not carry: Later — fail-closed on purpose, task owner, message 4

## Repository context

Owners: #940 `.hooks/challenge.py` (`reviewed_by`, `announce`, `shipping_note`), `.hooks/challenge_carry.py` (`carry_to`, `clean_start`, `_settled_in_code`), `.hooks/challenge_host.py` (`finished`, `shown`); #955 `.hooks/challenge_carry.py`; #1004 `.hooks/challenge.py` (`review`, `failure_kind`, `challenge`) and the runner `.hooks/process_group.py`; #1012 `.agents/skills/he/semgrep/performance.yaml` (the JSON column rule near line 11107) and `tests/fixtures/performance/schema.sql.txt`; #1014 `.hooks/bloat_audit.py` (`_resolve_js_spec`) and `tests/test_bloat_audit.py`. Every owner matches the brief; none is in the list of files held by branches in flight.
Same cause: `challenge_carry.py` also reads `tsconfig.json` aliases for its import check; it is a different job (it decides a carry) and stays.
Single source: the model name comes from the existing role profile (`role_config(reviewer, "reasoning", ...)`), not a new table.

## Decisions + authorization

Blockers: The second reader has not run: the task owner starts it on this plan ("I run the second reader on your plan; do not run one yourself."). The baseline test run waits for the task owner's go, since other builders are timing hooks.
Handoff: Clarification
Authority: Autonomous — the task owner's brief, "Hand back at about 60 commits if not done." and the standing rulings of 9 Dec in COMMON-BUILDER-RULES.md

## Acceptance + steps

- [x] #940 a big change with a same-agent fallback is labelled with its model and not carried → `tests/test_challenge_same_model.py::test_a_same_model_result_names_its_model_in_the_challenge_and_ship_lines` and `::test_a_same_model_result_on_a_big_change_does_not_carry_over_a_rebase`: red on develop (no `same_model_text`; the carried record was returned), green after commit `6a7b43a4e`
- [x] #940 a small change keeps and carries its same-model result, labelled → `::test_a_same_model_result_on_a_small_change_still_carries_with_its_label`
- [x] #940 a rerun at the same head tries the other agents first, their result replaces the same-model one, and the reviewer order is unchanged → `::test_a_same_model_result_on_a_big_change_is_not_shown_again_for_the_same_head`, `::test_a_later_run_tries_the_other_agents_first_and_their_result_replaces_the_same_model_one` and `::test_a_same_model_result_on_a_small_change_is_shown_again_for_the_same_head`; `tests/test_challenge_host.py::test_a_host_session_of_the_same_agent_is_marked_as_a_fresh_session` changed to say that a big change's same-model result asks again
- [x] #955 already built, no code change → `tests/test_challenge_carry.py::test_a_clean_review_of_a_long_branch_carries_across_many_unrelated_base_commits` (3 commits over 10 unrelated base commits carry) and `::test_a_review_does_not_carry_when_the_base_changed_another_part_of_a_file_of_the_change` (same patch, a changed PR file, opens a review); both pass on develop `386705e35`; the existing rows for a changed patch and a changed message stay
- [x] #1004 a reviewer whose last error line is a quota error and which prints nothing for 60 s is a quota failure, the next reviewer runs, and the result is never clean → `tests/test_challenge_quiet.py` (3 tests plus 1 parameter): red on develop (`QUIET_SECONDS` absent; with it set, the measured run was recorded as "timed out"), green after commit `f4ff9c1b4`; near misses: a quota word in echoed prompt or file text, and a quota line that more output followed
- [x] #1012 `->>` on an element of a claim list taken from `auth.jwt()` or meta data passes; a stored column read through a `jsonb_*` function is flagged → rows in `tests/fixtures/performance/schema.sql.txt`: red on develop (2 flagged that must pass, 2 not flagged that must be), green after commit `cde3fee18`; `tests/test_hot_paths.py` and `tests/test_semgrep_rule_check.py` pass
- [x] #1014 `@/b` in `packages/app/src/a.ts` resolves to `packages/app/src/b.ts` through the nearest `tsconfig.json` paths entry, else the nearest package's `src` and root → `tests/test_bloat_audit.py` (4 tests): 2 red on develop, the cross-package and repo-root rows pass on both; green after commit `fe1f1cf2c`
- [x] File length: `.hooks/challenge.py` grew to 1,053 lines, over the 1,000 limit (HE-FILE-LENGTH), so the review labels (`same_model_text`, `counts_once`, `fresh_review`, `reviewed_by`) moved to `.hooks/challenge_label.py` and the quiet quota stop (`QuietQuota`, `FAILURE_WORDS`) to `.hooks/challenge_quiet.py`; `challenge.py` is 974 lines; both modules join `known_first_party`; the nine challenge test files pass (274) and the static gates and Semgrep pass
- [x] Review rounds (`challenge --local --host claude`, owner message 7). Round 1 on `0b253bdf5`: codex over its quota, agy over its quota, so a fresh claude session (model opus) reviewed: 5 findings, all fixed (a same-model review of a big change steered later runs; a settled result lost its model; the claim-list exemption hid later stored reads; a commented tsconfig lost its mapping; an unreached alias fallback). Closing round on `d61bb9f4c`: same fallback, claude opus: 4 findings, all fixed in `cdf5b22b4` and the commits after it (a host session's same-model result was dropped before its asker saw it, so `ask` looped; the two new modules were not review inputs; on the host path the label named the configured model, not one the harness reported; the exemption also covered `jsonb_each`; an alias argument no caller needed). No further round, per the common rules of 9 Dec. Neither round was by another agent, so each result is a same-model result; this branch's own change is big, so by the #940 rule neither carries.
- [x] Last round (task owner, message 8): `challenge --local --base d61bb9f4c` was refused, because the same-model result at that head no longer counts as a completed review of the branch (#940 on purpose; `tests/test_challenge_same_model.py` asserts it), so the round ran as an open review of the whole branch at `3b9f75e83` (claude opus, same fallback): 2 findings. The claim read of a jsonb function argument looked only at its first token, so a `coalesce` around a claim was flagged: fixed with a test row in the commit after the red row. The plan step named a scoped round that cannot run: this row now says what ran. No further round.
- [ ] Limits: the batch stays under 60 commits; hand back the rest at about 60 → 12 commits over `origin/develop` at this point
- [x] No file in `capture_fresh.TAKING_FILES` changes → `git diff --name-only origin/develop` against that set: none touched
- [ ] Complete check: `python3 .hooks/hard-eng.py check --base origin/develop --plan-stage Complete`, run once at the end
- [ ] Work counts, head against base, inside the real `check` scopes → Verification

## Baseline + execution

Result: Passed
Evidence: Base `origin/develop` at `386705e35`, the focused files `tests/test_challenge.py`, `test_challenge_carry.py`, `test_challenge_delta.py`, `test_challenge_host.py`, `test_challenge_look_order.py`, `test_challenge_rules.py`, `test_bloat_audit.py`, `test_semgrep_rule_check.py` and `test_supabase_setup.py`: 271 passed in 247 s, exit 0, before any hook edit (the test workers imported the hooks at their start).
Execution: one builder; for each fix a failing test commit, then the fix commit. Estimate: #940 5 commits, #955 2 (or 0 if no gap shows), #1004 3, #1012 3, #1014 2, plus plan and record commits.

## Risks + recovery

#1004: only the codex error form is measured (a real `codex exec` over its quota exits with `ERROR: You've hit your usage limit ...` after an echoed prompt); the Claude and agy forms are not, and they keep the 1800 s limit. #1012: the exempt statement must hold only claim-element reads up to its `;`, so a statement that also reads a stored column keeps its finding; one line that has both a function read of a stored column and a `->>` read gives two findings. Recovery: revert the commits; there is no non-Git step.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Pending
Evidence: Pending
E2E: N/A — agent tool commands with no user journey
Real service: N/A — the change adds no call to an outside service; the tests start local stand-in programs for the reviewers
AI calls: N/A — no AI call is added
Retro: Pending

Delivery target: Merge
Delivery: Pending — required remote proof.
