# Fewer CI rounds: pinned Semgrep packs, gate faults before the plan refusal, a Fallow preview, the added-line split and a GitLab tool cache

Status: Ready

## Outcome + scope

The security gate reads the Semgrep registry packs `p/python`, `p/javascript`, `p/typescript`, `p/react` and `p/nextjs` from a pinned commit of the public rules repository, so a commit gives the same result on every day and machine, and the gate store keys stay stable. The full check runs its gates before it reports a plan stage refusal. A Fallow gate that the failed tests block prints a coverage-free preview. A failed report gate splits its findings into the change's own lines and the rest. The GitLab job keeps a tool cache and names the token. `comments` compiles its switch-off patterns only when it reads them. Non-goals: `p/default`, the retry design of #1154, #1098, and the bump-job refresh of the pinned packs.
Journeys: N/A — Hard Eng has no app screens; the change is check output, Semgrep rule loading and the generated GitLab job.

## Sources + coverage

Sources: issue #1178 body, read in full; issue #1154 body, read in full; issue #1098 body, read in full; issue #1080 body, read in full; issue #1048 body, read in full; issue #1042 body and its one comment, read in full; issue #1028 body, read in full; issue #1003 body, read in full; the coordinator's task brief in this session, read in full
Reviewer: Pending — the second reader runs on these rows next.
Deliverables: None

- #1178 the registry packs download at each run, so an upstream rule change turns a project red: In scope — The security gate reads the pinned packs and no registry
- #1178 snapshot each pack at a fixed version, as tool pins do: In scope — The security gate reads the pinned packs and no registry
- #1178 a commit gives the same result on every day and machine, and runs need no rule download: In scope — The security gate reads the pinned packs and no registry
- #1178 the license of the registry rules: Proposal — the Semgrep Rules License v1.0 forbids distribution, so this repository holds only the rule ids of each pack, the commit and a hash of each pack's built rules; each run fetches the rules from the public repository at that commit, as Semgrep fetched the registry; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md line 12)
- #1178 rule ids stay as the registry printed them, so debt records, `--exclude-rule` and `nosemgrep` keep working: In scope — Findings from a pinned pack keep the registry rule id
- #1178 `p/default` of basic mode: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md line 12); 18 of its 1,074 rules come from a second repository under another license, so one pinned commit cannot supply it
- #1178 the dependency bump job refreshes the snapshot through a tested PR: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md line 12); `python3 .hooks/semgrep_packs.py <commit>` writes the new pin by hand now; the bump job wiring waits until the pin has run on real projects
- #1178 the release comparison shows each new finding before it reaches a project: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md line 12); it follows the bump job wiring above
- #1154 find why the first run reused no stored result: In scope — The gate store key of a pinned pack is the same in each run and reads no network
- #1154 the retry of the left files gives a different outcome from the first scan: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md line 12); the issue has no reproduction, so no test can show that a changed retry helps; the stable store key removes the reported store miss
- #1154 a file that no scan read in full still fails the gate: In scope — A file that every scan ran out of time on still fails
- #1098 shared gates run with no package install when no package reads a change: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md line 12); no gate field links a shared gate to a package, so a fix must guess the package or add new config, and the issue says a project with a root package cannot reach it
- #1080 compile the six switch-off patterns only on the path that reads them: In scope — Loading comments compiles none of the six switch-off patterns
- #1080 both paths are no slower: In scope — The hook work counts of head are at most base
- #1080 `comments.py` stays under the 1,000-line gate: In scope — Loading comments compiles none of the six switch-off patterns
- #1048 when the coverage source fails, the analyzer runs without coverage and prints its findings marked "preview; coverage scores not checked": In scope — A blocked Fallow gate prints a coverage-free preview
- #1048 the gate stays BLOCKED, so the preview is never a pass: In scope — A blocked Fallow gate prints a coverage-free preview
- #1048 a Dart Decimate gate, which cannot run without coverage: Proposal — it stays blocked with no preview; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md line 12)
- #1042 each failing gate prints "on lines this change adds: N; elsewhere: M" and lists the N first: In scope — A failed report gate lists the change's own findings first with both counts
- #1042 gates whose tool prints its own output: Proposal — the split covers the gates whose findings Hard Eng prints from a report; a tool that prints its own lines keeps its order; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md line 12)
- #1042 exit codes and strictness stay the same: In scope — A failed report gate lists the change's own findings first with both counts
- #1042 no hook gets slower; the work runs in `check` and CI only: In scope — The hook work counts of head are at most base
- #1028 run the gates that do not read the plan first, report their results, then the plan stage refusal; the exit code stays a failure: In scope — The full check runs its gates before it reports a plan refusal
- #1028 the quick check of the Stop hook: Proposal — it still stops at once, because a deferred refusal there runs every gate at each Stop while a plan is Draft, which makes the hook slower; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md line 12)
- #1003 a cache entry for the tool root, keyed by the tool pins: In scope — The GitLab job caches its tools under a key from the pins
- #1003 setup names the CI variable for a read-only GitHub token, and a 403 fails freshness with that hint: In scope — A GitHub rate limit in freshness names the token variable
- #1003 a notice when the file has no managed marker but names Hard Eng: In scope — Setup names a kept GitLab job that no longer updates
- #1003 these run only in CI and setup, so no hook gets slower: In scope — The hook work counts of head are at most base

## Repository context

Owners: `.hooks/hot_paths.py` (`semgrep_options`, the run-time Semgrep command), `.hooks/semgrep_packs.py` (new: the pinned packs, loaded only when a scan names a pinned pack), `.hooks/semgrep_packs.json` (the pin data: commit, ids, hashes), `.hooks/gate_cache.py` (`rule_material`, the store key), `.hooks/gate_runner.py` (`run_settled`, `check`), `.hooks/change_size.py` (`judged_stage`), `.hooks/debt.py` (`refused_at_end`), `.hooks/gate_schedule.py` (`start`, the BLOCKED action), `.hooks/fallow_settings.py` (`without_coverage`), `.hooks/reports.py` (`print_findings`), `.hooks/comments.py` (`diff_lines`, the switch-off patterns), `.hooks/gitlab_ci.py`, `.hooks/freshness.py`.
Same cause: #870 pinned the Semgrep tool but left its rules live; this pins the rules. #1074 moved rule findings after the gates in the full check; #1028 uses the same deferral for the plan refusal. #944 kept independent gates running after a failed step. Other places that fetch a live registry pack: `gate_cache.registry_pack` (now used only for packs that are not pinned) and `basic_mode` (`p/default`, Later above).
Single source: the pinned pack list and ids → `.hooks/semgrep_packs.json`; the coverage-free Fallow command → `fallow_settings.without_coverage` (reused); added lines → `comments.diff_lines` (reused); the deferred refusal print → `debt.refused_at_end` (reused). Searched `.hooks` for `p/python`, `registry_pack`, `BLOCKED`, `changed_lines` and `TOOL_ROOT`; no other copy found.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — coordinator brief in this session: "Do the work yourself on a new branch `fix/ci-rounds-semgrep` from develop." and "Design choices inside these issues are yours to settle."; the coordinator merges.

## Acceptance + steps

- [ ] The security gate reads the pinned packs and no registry: `--config p/python` becomes a local rules file built from the pinned commit; its rules hash matches the pin; a hash mismatch or a failed fetch fails the gate; no registry call → `tests/test_semgrep_packs.py::test_a_pinned_pack_becomes_a_local_file_with_the_pinned_hash` + `tests/test_semgrep_packs.py::test_a_pack_whose_rules_differ_from_the_pin_fails`
- [ ] Findings from a pinned pack keep the registry rule id, and a pack rule named by `--exclude-rule` is left out of the built file → `tests/test_semgrep_packs.py::test_findings_from_a_pinned_pack_keep_the_registry_rule_id` + `tests/test_semgrep_packs.py::test_an_excluded_pack_rule_is_left_out`
- [ ] The gate store key of a pinned pack is the same in each run and reads no network → `tests/test_semgrep_packs.py::test_the_store_key_of_a_pinned_pack_reads_no_network`
- [ ] A file that every scan ran out of time on still fails → `tests/test_semgrep_rescan.py::test_a_file_that_every_scan_ran_out_of_time_on_fails_and_the_message_counts_the_scans`
- [ ] Real-tool comparison: the registry packs and the pinned packs give the same findings and ids on the same files → N/A for a unit test; the PR gives the count of inputs and agreements
- [ ] Loading comments compiles none of the six switch-off patterns, and switch-offs are still found → `tests/test_comments_compiles.py::test_loading_comments_compiles_no_switch_off_pattern`
- [ ] A blocked Fallow gate prints a coverage-free preview and the check still fails → `tests/test_gate_speed.py::test_a_blocked_fallow_gate_prints_a_coverage_free_preview`
- [ ] A failed report gate lists the change's own findings first with both counts → `tests/test_reports_split.py::test_a_failed_report_gate_lists_the_changes_own_findings_first`
- [ ] The full check runs its gates before it reports a plan refusal → `tests/test_push_check.py::test_the_full_check_runs_its_gates_before_it_reports_a_plan_refusal`
- [ ] The GitLab job caches its tools under a key from the pins → `tests/test_gitlab_ci.py::test_the_gitlab_job_caches_its_tools_under_a_key_from_the_pins`
- [ ] A GitHub rate limit in freshness names the token variable → `tests/test_freshness.py::test_a_github_rate_limit_names_the_token_variable`
- [ ] Setup names a kept GitLab job that no longer updates → `tests/test_gitlab_ci.py::test_setup_names_a_kept_gitlab_job_that_no_longer_updates`
- [ ] The hook work counts of head are at most base for pre-push, session and guard → `uv run python hook_work.py --base origin/develop --case <installed project>` prints "counts head <= base: yes" for each

## Baseline + execution

Result: Passed
Evidence: Base CI: the Hard Eng run on develop 13d8a5f06 passed (https://github.com/sgaabdu4/hard-eng/actions/runs/48930903395). Probe: the registry served `p/python` 151 rules, `p/javascript` and `p/typescript` 74, `p/react` 4, `p/nextjs` 0; each rule equals the rule of the same id at semgrep-rules commit 8eb1ac1eaf0926a8b0434a68552f74edcda40db4. `p/default` has 1,074 rules; 18 are not in that repository. Semgrep 1.187.0 prefixes the id of a rule from a local file with its folder; `nosemgrep` with the short id still matches, `--exclude-rule` with the short id does not.
Execution: One builder (this session) builds each issue as one slice: failing test commit, then the fix. One second reader on the rows. `challenge --local`, the Complete check and hook work run together at the end.

## Risks + recovery

- A fetch of the rules repository fails or GitHub changes the archive: the gate fails with the reason; the pin hashes the built rules, not the archive bytes, so a new archive of the same commit still matches. Recovery: rerun, or move the pin.
- A pinned pack trails the registry: new upstream rules reach projects only when the pin moves. That is the intent of #1178.
- Undo: revert the PR; the registry packs then load again.

## ux_reference

N/A — no visible change; the work is check output and rule loading.

## Verification

Result: Pending
Evidence: Pending
E2E: N/A — no user journey; the check runs as a command line, and the tests run it.
Real service: N/A — the only outside calls are GitHub archive and registry reads for the pin, which the builder runs by hand for the comparison; tests use local fakes.
AI calls: N/A — no AI call.
Retro: Pending

Delivery target: PR
Delivery: Pending — required remote proof.
