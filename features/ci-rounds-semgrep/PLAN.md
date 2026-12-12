# Fewer CI rounds: pinned Semgrep packs, gate faults before the plan refusal, a Fallow preview, the added-line split and a GitLab tool cache

Status: Ready

## Outcome + scope

The security gate reads the Semgrep registry packs `p/python`, `p/javascript`, `p/typescript`, `p/react` and `p/nextjs` from a pinned commit of the public rules repository, so a commit gives the same result on every day and machine, and the gate store keys stay stable. The full and quick checks run their gates before they report a plan stage refusal. A Fallow gate that the failed tests block prints a coverage-free preview. A failed report gate splits its findings into the change's own lines and the rest. The GitLab job keeps a tool cache and names the token. `comments` compiles its switch-off patterns only when it reads them. Non-goals: `p/default`, the retry design of #1154, #1098, and the bump-job refresh of the pinned packs.
Journeys: N/A — Hard Eng has no app screens; the change is check output, Semgrep rule loading and the generated GitLab job.

## Sources + coverage

Sources: issue #1178 body, read in full; issue #1154 body, read in full; issue #1098 body, read in full; issue #1080 body, read in full; issue #1048 body, read in full; issue #1042 body and its one comment, read in full; issue #1028 body, read in full; issue #1003 body, read in full; the coordinator's task brief in this session, read in full
Reviewer: A second reader read only the eight issues and this plan. It found 6 source items with no row, 11 rows with a wrong status or a line that did not prove the item, and 7 acceptance lines that carried a rule with no source or Proposal row. Repaired: rows for #1028 "No hook gets slower", the #1003 `update.py` call and setup's token variable, the #1154 branch store and the VM time-outs, and the #1042 merge rule; the snapshot, the failed fetch and the rule ids are Proposal rows; #1028 now covers the quick check of its reproduction; each acceptance line names its source place or Proposal row; hook work covers all four entries. Declined: the coordinator, builders and self-hosted VM runners as roles, which ask for no outcome; #1154's retry change stays Later with its reason.
Deliverables: None

- #1178 the registry packs download at each run, so an upstream rule change turns a project red: In scope — The security gate reads the pinned packs and no registry
- #1178 a commit gives the same result on every day and machine: In scope — The security gate reads the pinned packs and no registry
- #1178 a pinned rule file per pack at a fixed version, as tool pins do, so runs need no rule download: Proposal — the Semgrep Rules License v1.0 forbids distribution, so this repository holds no rule file: it holds the rule ids of each pack, the commit and a hash of each pack's built rules; a machine fetches the rules from the public repository at that commit once and keeps the built file in its temp folder; a fresh CI runner fetches once per job, as it fetched the registry before; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md line 12)
- #1178 a failed fetch or a hash that differs from the pin: Proposal — the gate fails with the reason and never falls back to the registry, because a fallback brings back the drift; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md line 12)
- #1178 rule ids: Proposal — findings keep the id that the registry printed, so debt records, a project's `--exclude-rule` and Semgrep's inline rule comments keep working; Semgrep prefixes a local file's rules with its folder, so the report is read back to the registry id and an excluded pack rule is left out of the built file; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md line 12)
- #1178 the copied behavior of the registry packs: In scope — Real-tool comparison: the registry packs and the pinned packs give the same findings and ids on the same files
- #1178 `p/default` of basic mode: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md line 12); 18 of its 1,074 rules come from a second repository under another license, so one pinned commit cannot supply it
- #1178 the dependency bump job refreshes the snapshot through a tested PR: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md line 12); `uv run --no-project --with pyyaml python .hooks/semgrep_packs.py <commit> <packs>` writes the new pin by hand now; the bump job wiring waits until the pin has run on real projects
- #1178 the release comparison shows each new finding before it reaches a project: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md line 12); it follows the bump job wiring above
- #1154 find why the first run reused no stored result, a registry pack change: In scope — The gate store key of a pinned pack is the same in each run and reads no network
- #1154 find why the first run reused no stored result, a store from another branch: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md line 12); the issue's own facts name the live pack hash in the rule key, which this change removes; no evidence points at the branch store
- #1154 time-outs on self-hosted VM runners fail all 3 scans: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md line 12); the issue suspects paused VM hosts and has no reproduction; the stable store key lets a rerun reuse each clean file, which shortens the scan
- #1154 the retry of the left files gives a different outcome from the first scan: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md line 12); the issue has no reproduction, so no test can show that a changed retry helps; the stable store key removes the reported store miss
- #1154 a file that no scan read in full still fails the gate: In scope — A file that every scan ran out of time on still fails
- #1098 shared gates run with no package install when no package reads a change: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md line 12); no gate field links a shared gate to a package, so the install option must guess the package or add new config; the refusal option must read each shared command to find a package's tool, which is a new parser of every project's commands; the issue says a project with a root package cannot reach the case, and no installed project reported it
- #1080 compile the six switch-off patterns only on the path that reads them: In scope — Loading comments compiles none of the six switch-off patterns
- #1080 both paths are no slower: In scope — The hook work counts of head are at most base
- #1080 `comments.py` stays under the 1,000-line gate: In scope — `comments.py` keeps at most 1,000 lines
- #1048 when the coverage source fails, the analyzer runs without coverage and prints its findings marked "preview; coverage scores not checked": In scope — A blocked Fallow gate prints a coverage-free preview marked "preview; coverage scores not checked"
- #1048 the gate stays BLOCKED, so the preview is never a pass; with a failing test the run lists the findings and exits 1: In scope — stays BLOCKED and the check exits 1
- #1048 a Dart Decimate gate, which cannot run without coverage: Proposal — it stays blocked with no preview; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md line 12)
- #1042 each failing gate prints "on lines this change adds: N; elsewhere: M" and lists the N first; one added-line finding and two old ones print 1 and 2: In scope — A failed report gate lists the change's own findings first with both counts
- #1042 gates whose tool prints its own output: Proposal — the split covers the gates whose findings Hard Eng prints from a report; a tool that prints its own lines (Ruff, Pyrefly) keeps its order, because Hard Eng would need a parser for each tool's text; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md line 12)
- #1042 exit codes and strictness stay the same: In scope — A failed report gate lists the change's own findings first with both counts
- #1042 the merge rule "your added lines have 0 findings": Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md line 12); not adopted: the issue comment keeps the stricter rule, repair every finding
- #1042 no hook gets slower; the work runs in `check` and CI only: In scope — The hook work counts of head are at most base
- #1028 run the gates that do not read the plan first, report their results, then the plan stage refusal; the exit code stays a failure: In scope — The full and quick checks run their gates before they report a plan refusal, and still fail
- #1028 no hook gets slower: In scope — The hook work counts of head are at most base
- #1028 a Stop or pre-push run that the plan refuses: Proposal — the run now does its gates before the refusal, as the issue's Suggestion asks; a run that the plan does not refuse does no added work; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md line 12)
- #1003 a cache entry for the tool root, keyed by the tool pins: In scope — The GitLab job caches its tools under a key from the pins
- #1003 a 403 fails freshness with the token hint: In scope — A GitHub rate limit in freshness names the token variable
- #1003 setup names the CI variable for a read-only GitHub token: In scope — Setup names the GitHub token variable when it writes the GitLab job
- #1003 `update.py:65` calls `api.github.com` with no token: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md line 12); those calls run in setup and the update PR flow, not in the GitLab check job, and they read the same `GITHUB_TOKEN` that the job passes once the project sets it, as the setup notice now asks
- #1003 a notice when the file has no managed marker but names Hard Eng: In scope — Setup names a kept GitLab job that no longer updates
- #1003 these run only in CI and setup, so no hook gets slower: In scope — The hook work counts of head are at most base

## Repository context

Owners: `.hooks/hot_paths.py` (`semgrep_options`, the run-time Semgrep command), `.hooks/semgrep_packs.py` (new: the pinned packs, loaded only when a scan names a pinned pack), `.agents/skills/he/semgrep/packs.json` (the pin data: commit, ids, hashes; setup installs it beside Hard Eng's Semgrep rules), `.hooks/gate_cache.py` (`rule_material`, the store key), `.hooks/gate_runner.py` (`run_settled`, `check`), `.hooks/change_size.py` (`judged_stage`, `deferred_stage`), `.hooks/debt.py` (`refused_at_end`), `.hooks/gate_schedule.py` (`start`, the BLOCKED action), `.hooks/fallow_settings.py` (`without_coverage`, `run_preview`), `.hooks/reports.py` (`print_findings`), `.hooks/debt_rules.py` (`added_places`, `ordered_findings`, the split), `.hooks/comments.py` (the switch-off patterns), `.hooks/rust_settings.py` (the Rust `cfg_attr` check that left `comments.py`), `.hooks/gitlab_ci.py`, `.hooks/freshness.py`.
Same cause: #870 pinned the Semgrep tool but left its rules live; this pins the rules. #1074 moved rule findings after the gates in the full check; #1028 uses the same deferral for the plan refusal. #944 kept independent gates running after a failed step. Other places that fetch a live registry pack: `gate_cache.registry_pack` (now used only for packs that are not pinned) and `basic_mode` (`p/default`, Later above).
Single source: the pinned pack list and ids → `.agents/skills/he/semgrep/packs.json`; the coverage-free Fallow command → `fallow_settings.without_coverage` (reused); added lines → `debt_rules.added_places` (reused); the deferred refusal print → `debt.refused_at_end` (reused). Searched `.hooks` for `p/python`, `registry_pack`, `BLOCKED`, `changed_lines` and `TOOL_ROOT`; no other copy found.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — coordinator brief in this session: "Do the work yourself on a new branch `fix/ci-rounds-semgrep` from develop." and "Design choices inside these issues are yours to settle."; the coordinator merges.

## Acceptance + steps

- [ ] The security gate reads the pinned packs and no registry (#1178 "the same commit gives different results on different days"; rules: the `#1178 a pinned rule file per pack` and `#1178 a failed fetch` Proposal rows): `--config p/python` becomes a local rules file built from the pinned commit; its rules hash matches the pin; a hash that differs fails the gate; no registry call → `tests/test_semgrep_packs.py::test_a_pinned_pack_becomes_a_local_file_with_the_pinned_hash` + `tests/test_semgrep_packs.py::test_a_pack_whose_rules_differ_from_the_pin_fails`
- [ ] Findings from a pinned pack keep the registry rule id, and a pack rule named by `--exclude-rule` is left out of the built file (rule: the `#1178 rule ids` Proposal row) → `tests/test_semgrep_packs.py::test_findings_from_a_pinned_pack_keep_the_registry_rule_id` + `tests/test_semgrep_packs.py::test_an_excluded_pack_rule_is_left_out`
- [ ] The gate store key of a pinned pack is the same in each run and reads no network (#1154 "The rule key holds a hash of each live registry pack") → `tests/test_semgrep_packs.py::test_the_store_key_of_a_pinned_pack_reads_no_network`
- [ ] A file that every scan ran out of time on still fails (#1154 Suggestion 3) → `tests/test_semgrep_rescan.py::test_a_file_that_every_scan_ran_out_of_time_on_fails_and_the_message_counts_the_scans`
- [ ] Real-tool comparison: the registry packs and the pinned packs give the same findings and ids on the same files (rule: `AGENTS.override.md`, code that copies how another tool behaves) → N/A — the test suite must not call the registry; the builder runs Semgrep 1.187.0 with each registry pack and with its pinned build on the same files, and Verification gives the count of findings and agreements
- [ ] Loading comments compiles none of the six switch-off patterns, and switch-offs are still found (#1080 Suggestion) → `tests/test_comments_compiles.py::test_loading_comments_compiles_no_switch_off_pattern`
- [ ] `comments.py` keeps at most 1,000 lines (#1080 "a split must also stay under the 1,000-line size gate") → `tests/test_gitlab_ci.py::test_gitlab_paths_protected_and_hooks_stay_under_limits`
- [ ] A blocked Fallow gate prints a coverage-free preview marked "preview; coverage scores not checked", stays BLOCKED and the check exits 1 (#1048 Suggestion 1 to 3; rule: the `#1048 a Dart Decimate gate` Proposal row) → `tests/test_fallow_preview.py::test_a_blocked_fallow_gate_prints_a_coverage_free_preview` + `tests/test_fallow_preview.py::test_a_coverage_reader_that_needs_coverage_gets_no_preview` + `tests/test_fallow_preview.py::test_a_full_check_prints_the_preview_findings_and_fails_only_on_the_tests`
- [ ] A failed report gate lists the change's own findings first with both counts: one added-line finding and two old ones print "on lines this change adds: 1; elsewhere: 2", and the gate's exit result is unchanged (#1042 Suggestion 1 to 3; rule: the `#1042 gates whose tool prints its own output` Proposal row) → `tests/test_reports_split.py::test_a_failed_report_gate_lists_the_changes_own_findings_first`
- [ ] The full and quick checks run their gates before they report a plan refusal, and still fail (#1028 Suggestion) → `tests/test_quick_check.py::test_the_full_and_quick_checks_run_their_gates_before_they_report_a_plan_refusal`
- [ ] The GitLab job caches its tools under a key from the pins (#1003 Suggestion 1) → `tests/test_gitlab_ci.py::test_the_gitlab_job_caches_its_tools_under_a_key_from_the_pins`
- [ ] A GitHub rate limit in freshness names the token variable (#1003 Suggestion 2) → `tests/test_gitlab_ci.py::test_a_github_rate_limit_names_the_token_variable`
- [ ] Setup names the GitHub token variable when it writes the GitLab job (#1003 Suggestion 2) → `tests/test_gitlab_ci.py::test_setup_names_the_github_token_variable`
- [ ] Setup names a kept GitLab job that no longer updates (#1003 Suggestion 3) → `tests/test_gitlab_ci.py::test_setup_names_a_kept_gitlab_job_that_no_longer_updates`
- [ ] The hook work counts of head are at most base (#1028, #1042, #1003 "No hook gets slower"; #1080 "Keep the change only if both paths are no slower") → N/A — no test can time a real hook; `uv run python hook_work.py --base origin/develop --case <installed project>` must print "counts head <= base: yes" for session, stop, pre-push and guard, and Verification records its lines

## Baseline + execution

Result: Passed
Evidence: Base CI: the Hard Eng run on develop 13d8a5f06 passed (https://github.com/sgaabdu4/hard-eng/actions/runs/48930903395). Probe: the registry served `p/python` 151 rules, `p/javascript` and `p/typescript` 74, `p/react` 4, `p/nextjs` 0; each rule equals the rule of the same id at semgrep-rules commit 8eb1ac1eaf0926a8b0434a68552f74edcda40db4. `p/default` has 1,074 rules; 18 are not in that repository. Semgrep 1.187.0 prefixes the id of a rule from a local file with its folder; an inline rule comment with the short id still matches, `--exclude-rule` with the short id does not.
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
Real service: Passed — GitHub source archive and Semgrep registry: `uv run --no-project --with pyyaml python .hooks/semgrep_packs.py 8eb1ac1eaf0926a8b0434a68552f74edcda40db4 p/javascript p/nextjs p/python p/react p/typescript` read the five registry packs (74, 0, 151, 4 and 74 rules) and the archive of semgrep/semgrep-rules at that commit, and found every rule id there; the comparison run built each pack from a fresh archive download and matched each pinned hash.
AI calls: N/A — no AI call.
Retro: Pending

Delivery target: PR
Delivery: Pending — required remote proof.
