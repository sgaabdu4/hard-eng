# Slice 13 — Send limits in visible scheduled handlers

Status: Complete
Parent: features/speed-harness/PLAN.md

## Outcome + scope

Promote HE-SEND-LIMIT to a check for direct Appwrite email sends in visible scheduled and queue handlers and their same-file `waitUntil` helpers. Use the existing CI security scan. Keep other indirect sends, deployment schedules, and provider billing under review.
Journeys: N/A — the evaluation scanned source files and delivered no messages.

## Sources + coverage

Sources: [Parent plan](../PLAN.md) and [send-limit ticket](../wayfinder/send-limit-check.md), both read in full.
Cloudflare's module Worker APIs give the execution context as the third parameter of `scheduled(controller, env, ctx)` and `queue(batch, env, ctx)`. The scan follows `ctx.waitUntil(sendDigest(env))` from that parameter. [Scheduled handler](https://developers.cloudflare.com/workers/runtime-apis/handlers/scheduled/#syntax) · [Queue consumer](https://developers.cloudflare.com/queues/configuration/javascript-apis/#consumer)
Reviewer: A second reader found 14 gaps in the Draft. The coordinator used them to set the timing limits and expand the candidate coverage. The coordinator later reopened the slice to repair the registry overhead while keeping the accepted detector.
Deliverables: None

The Writing Great Skills Reader clarified the recognized handlers, the awaited branch and the stored limit that review must verify. The safety sentence now appears within the first text read after the requirement heading. Claude and Codex each reported `PASS send-limit-rule-reader #1` on the final rule text. Claude's native delta review ended with `VERDICT: clean`.

- Visible scheduler and queue handlers: In scope — Report uncapped direct Appwrite email in visible schedulers and queue handlers
- Deployment, provider, and indirect sends: In scope — Record the installed-tree finding counts and the forms left to review
- Registry, gate-debt, and update rollout: In scope — Limit installed proof analysis to project requirements

The scheduler-in-code draft found 0 true and 0 false findings in 26 installed trees. Precision is unmeasured. This pattern would guard future code.

| Draft pattern | True | False | Disposition |
| --- | ---: | ---: | --- |
| Scheduler in code, including `Deno.cron`, scheduled and queue listeners, and Workers scheduled and queue methods | 0 | 0 | Check the direct Appwrite email subset in CI. |
| Appwrite `createPush` with `ID.unique()` | 0 | 3 | Decline. Two caps were in callers. One send was reached only by a person-started command. |
| Appwrite `createEmail` with `ID.unique()` in a config-linked handler | 1 | 0 | Keep as guidance. The true hit required a cross-repository join. |
| Generic `messages.create` as SMS | 0 | 1 | Decline. It matched a billed LLM call with a stored attempt cap. |
| Appwrite SMS, other email and push SDKs, chat, direct provider URLs, and Python forms | 0 | 0 | Keep as guidance. The ticket measured no precision for these forms. |

The ticket found indirect sends in two installed projects and attributed no draft-rule findings to them. Appwrite config linked six of twelve schedules to same-tree source. Supabase config linked zero of three jobs.

## Repository context

Owners: [prepare_command](../../../.hooks/gate_runner.py) invokes [semgrep_options](../../../.hooks/hot_paths.py) for the security gate. That path loads the candidate alongside the performance pack and uses the same generated-file rewrite. [scan_findings](../../../.hooks/scan_findings.py) reports the file, line, rule ID, and diagnostic. [requirement_registry](../../../.hooks/requirement_registry.py) reads `Proof:` lines and requires a registered proof for a checked HE rule.
Same cause: Both proof passes classified every installed reference as a possible test. The registry now removes Hard Eng references from installed proof analysis after the independent reference validation. The public test lookup still handles every registered requirement. SessionStart now filters non-input Markdown and YAML names before the shared file listing constructs paths or checks file types.
Single source: [requirements.md](../../../.agents/skills/he/references/requirements.md#he-send-limit) owns HE-SEND-LIMIT. [send-limit.yaml](../../../.agents/skills/he/semgrep/send-limit.yaml) owns matching and the diagnostic.

[scaffold_files](../../../.hooks/update.py) includes the pack in the release and [changed_gate_keys](../../../.hooks/update_gates.py) marks security as affected. [update-pr](../../../.hooks/update_pr.py) runs the candidate release's `adopt --update` before publishing. Explicit debt adoption measures the rule and records old findings. Local check and pre-push leave that debt to CI. [debt_update](../../../.hooks/debt_update.py) rescans in CI to verify the record. Under HE-DEBT-SHRINK-ONLY, existing findings become debt during adoption, fixes shrink the record, and a new finding beyond that record fails.

## Decisions + authorization

Blockers: None
Authority: The coordinator authorized fixing registry and SessionStart overhead at their owners. Keep the accepted detector and prove hook counts and clean CI timing before delivery.
Review declined: .agents/skills/he/semgrep/send-limit.yaml:480 .agents/skills/he/semgrep/send-limit.yaml:498 tests/test_send_limits.py:49 Worker fetch arrows may be read as scheduled or queue sends :: Pinned Semgrep leaves the `interactive-arrow-async` and `interactive-arrow-sync` sends clean in the exact-location proof.
Review declined: .agents/skills/he/semgrep/send-limit.yaml:281 Inline function callbacks are missed :: Pinned Semgrep reports the exact uncapped `cron-inline-function` and `queue-inline-function` locations and leaves their capped counterparts clean.
Review declined: .agents/skills/he/semgrep/send-limit.yaml:514 tests/test_send_limits.py:34 Remove same-file `waitUntil` helper tracing :: The coordinator ruled on 15 Dec 2026 that the required helper path stays checked. The pinned `wait-until` fixture reports the uncapped location and passes its capped counterpart.

## Acceptance + steps

- [x] Logic: Compare the rejected shared placement with base through the existing Semgrep invocation in the standard pre-push case. Record counts and CPU. → N/A — measured by the native `hook_work.py` comparison below.
- [x] Logic: Record two forced cold scans per side on Hard Eng and three installed trees. Keep the four target sets, timing spread, and findings comparable. → N/A — matched full-tree security scans below.
- [x] Logic: Record the installed-tree finding counts and the forms left to review. → N/A — the installed-tree ticket and recorded counts give the review evidence.
- [x] Regression: Limit installed proof analysis to project requirements and keep validating every referenced ID in `.hooks/requirement_registry.py`. → `tests/test_requirements.py::test_installed_proof_checks_only_classify_project_references`.
- [x] Logic: Report uncapped direct Appwrite email in visible schedulers and queue handlers. Pass guarded sends and declined shapes. Assert the exact normalized rule ID, file, and line. → `tests/test_rule_proofs.py::test_each_checked_rule_check_fails_its_fixture`.
- [x] Logic: Register HE-SEND-LIMIT with its check proof, select it in the existing CI security scan, and leave ordinary local checks and hooks free of the rule. → `tests/test_send_limits.py::test_send_limit_is_a_registered_check` and `tests/test_send_limits.py::test_only_ci_adds_the_send_limit_rule_to_the_security_scan`.
- [x] Logic: Record existing findings through `adopt --update`. In CI, `judge_update` accepts the exact record, refuses a new finding, and verifies a smaller record after a fix. Local scans preserve unobserved send-limit debt. → `tests/test_send_limits.py::test_update_records_send_limit_debt_and_ci_verifies_exact_findings` and `tests/test_send_limits.py::test_only_a_scan_with_send_limits_can_clear_its_debt`.
- [x] Regression: Filter irrelevant startup inputs in `.hooks/project_files.py` and `.hooks/gate_config.py` before building paths or checking file types. Keep source length, exact exception and config validation. → `tests/test_line_counts.py::test_session_skips_scan_rules_before_checking_file_types`.
- [x] Logic: Measure every hook entry after the registry and SessionStart repairs. Run two clean forced security scans per side in CI mode and record any retries. → `tests/test_gate_speed.py::test_a_session_start_config_load_makes_no_more_calls_than_before`, native hook and CI timing evidence.

The seeded controls cover an unrelated SDK with the same method and a stable message ID. They also cover an interactive worker, a fetch listener, an unregistered handler, config-linked code, indirect sends, and the declined push and generic messaging calls. Guard cases cover an awaited predicate that returns, throws, continues a loop or wraps the send. A bare read, a post-send read and an in-memory lookup still leave a finding.

## Baseline + execution

Result: Passed
Evidence: The scoped Draft check at the rebased parent passed both file and commit secret scans. The parent delta since develop contained documentation only, so no package check applied. The earlier full Draft check timed out at 1,800 s with pytest at 88%. Secrets-history flagged a fixture key on a ref outside that branch point's history. Its security gate passed in 13.595 s using the warm slice 7 cache, with 890 saved passes and seven scanned targets. Seven performance tests and four focused starting cases passed. The full check remained incomplete.
Execution: The original trials measured the extra-config, combined, and CI-only placements. A per-function profile reproduced the 52-call Stop increase in the CI-only trial. The registry repair has its own red-first commit. The accepted rule was restored without changes to its patterns.

## Risks + recovery

- Zero findings across the installed trees leave precision unmeasured. The rule guards code added after that sample.
- The cold scan had substantial run-to-run variation. Installed 1 exceeded its base-only CPU spread. The pre-push call count gives the decisive comparison.
- Identical send lines in one file can share a debt fingerprint. The existing format represents those lines as a count.

## ux_reference

N/A — the check reports terminal diagnostics and changes no screen.

## Verification

Result: Passed
Evidence: The exact native rule proof passed with pinned Semgrep 1.187.0. Fifty focused send-limit, skill-link and requirement tests passed. The fixtures cover exact findings, exclusions, CI selection and update debt. Red-first cases cover inline construction, braced exits, a reservation branch and the third-parameter `waitUntil` receiver. The installed-proof test failed on both red cases and passed after the registry repair. The coordinator accepted the paired clean installed CI timing. Hard Eng's own 600 s security timeout is an HE-SLOWNESS-BUG owned by Slice 1, outside this slice. The earlier local Complete attempt found two complexity violations. Sharing CI activation and separating fixture generation from scan assertions fixed those violations, and 77 focused tests and the plan and regression order checks passed. The default hook comparison passed at every entry. The final rule-text move passed the native registry, Codex skill-size test, Biome, both model checks and a clean Claude delta review.
E2E: N/A — this evaluation changes no app journey.
Real service: N/A — the scanner reads source and calls no delivery provider.
AI calls: N/A — the evaluation changes no AI or paid-media calls.
Retro: Extra-config timing breached the spread → compare the candidate in the existing invocation. Profiling traced the CI-only overhead to irrelevant proof classification → `tests/test_requirements.py::test_installed_proof_checks_only_classify_project_references`. The session summary missed a refused configuration → inspect every raw hook ending. SessionStart checked file types for non-input metadata → `tests/test_line_counts.py::test_session_skips_scan_rules_before_checking_file_types`. Stop caught formatting, types and stale test names → run the native quick check before timing the final tree. The seeded `waitUntil` call used the wrong receiver → use Cloudflare's module signatures in the exact-location proof. The reference repeated canonical wording → link to HE-SEND-LIMIT and run the native registry. A judge read stopped before the safety sentence → put the sentence next to the definitions.
Delivery target: Merge
Delivery: Pending — PR checks and merge on develop. The PR CI check verifies the security gate on the combined branch.

### Scan and hook measurements

The first trial loaded the prototype as an extra config in the same Semgrep process. Hard Eng scanned 39 inputs with matching targets and findings. Base CPU was 6.394 and 6.260 s, and head CPU was 6.598 and 6.580 s. Mean CPU rose 0.262 s against a 0.134 s spread. Base wall was 22.429 and 20.239 s, and head wall was 24.001 and 23.767 s. Mean wall time rose 2.550 s against a 2.190 s spread. The first installed baseline ran for 497.775 s wall and 229.947 s CPU across 1,245 targets. The Hard Eng breach stopped the remaining samples.

The combined candidate was appended to the performance rules and used a required `createEmail` pattern. Native security commands scanned each sealed tree twice per side with the slice 7 file cache bypassed. Target sets and existing findings matched. The only scan notices were four identical partial parses on Installed 3. There were zero candidate findings. The spread is the larger of the two within-side ranges. Installed 1's base-only CPU spread was 1.009 s.

| Tree | Targets | CPU base / head samples (s) | CPU mean change / spread (s) | Wall base / head samples (s) | Wall mean change / spread (s) |
| --- | ---: | --- | --- | --- | --- |
| Hard Eng | 891 | 143.106, 183.530 / 152.570, 161.553 | −6.256 / 40.425 | 33.254, 45.475 / 33.797, 40.869 | −2.032 / 12.221 |
| Installed 1 | 1,241 | 158.616, 159.625 / 144.651, 187.370 | +6.890 / 42.719 | 69.322, 48.317 / 37.748, 62.125 | −8.883 / 24.376 |
| Installed 2 | 767 across two gates | 15.544, 23.661 / 15.557, 15.189 | −4.230 / 8.117 | 8.638, 12.401 / 8.330, 8.452 | −2.129 / 3.763 |
| Installed 3 | 92 | 5.681, 6.410 / 5.771, 6.098 | −0.111 / 0.729 | 3.575, 4.036 / 3.620, 3.731 | −0.131 / 0.461 |

The merged `hook_work.py` compared rules-only base and head in its standard local pre-push case. Base, head, and control exited 0 and each reached three gates including security. Counts were taken after one unmeasured run and CPU is the best of three per side in each run.

| Pre-push count | Base | Head | Control | Noise |
| --- | ---: | ---: | ---: | ---: |
| Calls | 34,296,093 | 35,087,078 | 34,296,140 | 111 |
| Imports | 2,016 | 2,016 | 2,016 | 0 |
| File opens | 3,590 | 3,590 | 3,590 | 0 |
| Process starts | 76 | 76 | 76 | 0 |
| Git starts | 61 | 61 | 61 | 0 |
| Regex compiles | 4,383 | 4,383 | 4,383 | 0 |
| Gates | 3 | 3 | 3 | 0 |

| Pre-push CPU (ms) | Base | Head | Control | Head − base | Control − base |
| --- | ---: | ---: | ---: | ---: | ---: |
| Run 1 | 12,684.8 | 11,871.8 | 12,024.4 | −813.0 | −660.4 |
| Run 2 | 11,858.5 | 11,892.3 | 11,495.7 | +33.9 | −362.8 |

The tool's CPU verdict was inside the control band. Head added 790,985 calls against 111 calls of noise, so the count verdict failed.

### Rejected CI-only trial

The candidate ran in the existing Semgrep pass in CI with the literal `createEmail` required for every match. The GitHub and GitLab tests proved the rule stayed out of local full checks and pre-push snapshots, and that the CI path skipped the pack on a Python-only tree. The focused test run passed 42 cases. The first placement added 130 Stop calls against eight calls of noise. Passing the CI mode through the runner reduced the measured increase to 52 calls against four calls of noise.

All raw end lines were inspected. Stop and pre-push reached their gates and every process exited 0. The raw SessionStart output reported runnable gates on base and control and a file-length refusal on head. That invalidates its apparent pass. The pre-push driver withheld a verdict because base and control disagreed on the strict file-open count, 3,618 versus 3,619.

| Hook entry | Calls base / head / control | Call noise | Count verdict | CPU verdict |
| --- | --- | ---: | --- | --- |
| Stop | 941,494 / 941,546 / 941,494 | 4 | Failed | Inside control band |
| Pre-push | 34,300,656 / 34,301,129 / 34,301,039 | 387 | No verdict | No timed samples |
| SessionStart | 196,035 / 71,749 / 196,007 | 28 | Incomparable outcomes | Incomparable outcomes |
| Guard | 4,899 / 4,899 / 4,899 | 0 | Passed | Inside control band |
| Guard sibling | 8,529 / 8,529 / 8,529 | 0 | Passed | Inside control band |

| Hook entry | Run 1 CPU base / head / control (ms) | Run 2 CPU base / head / control (ms) |
| --- | --- | --- |
| Stop | 5,482.5 / 4,841.7 / 5,084.6 | 4,583.2 / 4,685.4 / 4,888.3 |
| SessionStart, incomparable | 235.8 / 229.0 / 252.0 | 265.4 / 223.8 / 272.3 |
| Guard | 32.7 / 31.6 / 30.1 | 29.5 / 31.7 / 32.2 |
| Guard sibling | 34.7 / 31.3 / 31.5 | 32.2 / 30.9 / 31.1 |

The whole-check entry refused the prototype because `.hooks/gate_runner.py` reached 1,019 lines against the 1,000-line limit. The timing used the native security gate runner with CI checkout validation. Both sides used the same committed sources and a fresh gate store for every sample. They scanned the same 896 targets, with zero findings and zero errors in the settled reports. The head report held exactly one additional rule.

| Security-gate sample | Gate wall (s) | Runner CPU (s) | Scanner retries |
| --- | ---: | ---: | ---: |
| Base 1 | 46.921 | 206.461 | 0 |
| Head 1 | 48.455 | 210.271 | 0 |
| Head 2 | 46.596 | 206.645 | 0 |
| Base 2 | 186.065 | 427.181 | 2 |
| Base replacement | 209.161 | 416.832 | 1 |

The first pair of runs per side gave a raw wall-time difference of −68.968 s against a 139.144 s spread. The baseline retries make that difference unsuitable for estimating the rule's cost. Against the sole clean baseline, the head mean was +0.605 s within its own 1.859 s spread. The two clean baseline samples needed for the agreed comparison were unavailable. The Stop count failure independently rules out this placement.

### Retired red tests

The first six cases in `tests/test_send_limits.py` failed at their intended assertions in 149.91 s. The final rule-proof, routing, and debt tests replace these cases with exact location and record assertions.

The final selection test retains the rejected trial's local and pre-push exclusions and checks the JavaScript or TypeScript requirement on both CI services.

| Retired test | Assertion line | Protection it provided |
| --- | ---: | --- |
| `test_the_security_gate_reports_only_unbounded_unattended_email[deno-cron]` | 80 | Flag both cron argument forms and distinguish a stored-count guard from a process-local count. |
| `test_the_security_gate_reports_only_unbounded_unattended_email[listeners]` | 80 | Flag scheduled and queue listener sends and leave the fetch listener clean. |
| `test_the_security_gate_reports_only_unbounded_unattended_email[worker]` | 80 | Flag Workers scheduled and queue sends and pass the capped worker. |
| `test_the_security_gate_reports_only_unbounded_unattended_email[near-misses]` | 80 | Require a finding from the positive control alongside clean out-of-scope sends. |
| `test_a_send_limit_finding_can_be_recorded_as_gate_debt` | 92 | Record an emitted Semgrep finding as gate debt. |
| `test_send_limit_has_a_registered_check` | 98 | Require a checked registry entry for HE-SEND-LIMIT. |

### Stop profile and owner repair

The per-function profile reproduced 941,454 calls on base and control and 941,506 on the rejected CI-only placement. The only added requirement reference was the diagnostic in `send-limit.yaml`. It was validated once and classified as a possible test twice, once during covering-test discovery and once during enforcing-source discovery. Path construction and test classification added 50 calls. Registry functions added seven calls. CI setup saved five environment lookup calls.

| File | Function | Call change including built-ins called by that function |
| --- | --- | ---: |
| `.hooks/requirement_registry.py` | `requirement_references` | +2 |
| `.hooks/requirement_registry.py` | `validate_requirements` | +2 |
| `.hooks/requirement_registry.py` | `_covering_test_cached` | +1 |
| `.hooks/requirement_registry.py` | `unproven_requirements` | +2 |
| `.hooks/plans.py` | `_is_test` | +4 |
| `.hooks/plans.py` | `is_test_name` | +8 |
| Python `pathlib/__init__.py` | `PurePath.__init__`, `__new__`, `_parse_path`, `_raw_path`, `_tail` | +10, +4, +8, +4, +4 |
| Python `pathlib/__init__.py` | `PurePath.drive`, `name`, `parts`, `root` | +2 each |
| Python `_collections_abc` | `Mapping.get` | −1 |
| Python `os` | `_Environ.__getitem__`, environment encoder | −1, −3 |

The registry repair keeps the reference scan and copied-definition check. Installed projects only analyze their own requirement references for test coverage and enforcement. The red test captured unnecessary classification in an installed project with only Hard Eng rules and in a mixed project. The repaired run kept the mixed project test and rejected an unknown diagnostic reference.

### Clean CI security timing

The Hard Eng baseline hit the 600 s security-gate limit with the rule disabled. This happened with the default six workers and again with one worker. Sampling the default-worker core showed Semgrep pattern matching and OCaml garbage collection consuming the scan window. The fault predates the new rule.

The matched timing used the existing JavaScript security gate from a sealed installed tree. The native runner validated CI mode and used an empty gate store for each sample. Both arms scanned the same 15 targets. All four runs completed without a retry, parse error, or finding. The head arms held exactly one additional rule.

| Metric | Base samples (s) | Head samples (s) | Mean change (s) | Larger within-side spread (s) |
| --- | --- | --- | ---: | ---: |
| Gate wall | 97.410, 138.588 | 113.000, 130.312 | +3.657 | 41.178 |
| Runner CPU | 12.640, 13.438 | 13.333, 13.885 | +0.570 | 0.798 |

### Hook comparison after registry repair

The standard `hook_work.py` case compared the current develop with the installed slice files. Two later test-only commits and the parent ticket correction left the installed hook inputs identical. Counts are the minimum of three samples per side. The table lists two uninstrumented CPU runs per side after a warm-up. Cold CI timing used a separate empty slice 7 cache in every sample.

| Entry | Calls base / head / control | Call noise | Head − base | Count verdict |
| --- | --- | ---: | ---: | --- |
| Stop | 941,494 / 927,746 / 941,494 | 8 | −13,748 | Passed |
| Pre-push | 34,169,914 / 34,156,156 / 34,169,890 | 46 | −13,758 | Passed |
| SessionStart | 197,995 / 197,926 / 197,937 | 134 | −69 | Passed |
| Guard | 4,899 / 4,899 / 4,899 | 0 | 0 | Passed |
| Guard sibling | 8,529 / 8,529 / 8,529 | 0 | 0 | Passed |

Imports, file opens, process starts, Git starts, and regex compiles matched across all sides for each entry. All raw endings were read. Stop passed its quick gate. Pre-push passed security and both secret gates. SessionStart reported `Gates: ok.` on every side. Both guards exited normally.

| Entry | Run 1 CPU base / head / control (ms) | Run 2 CPU base / head / control (ms) | CPU verdict |
| --- | --- | --- | --- |
| Stop | 4,918.8 / 5,067.8 / 4,997.3 | 5,252.9 / 5,197.6 / 5,163.4 | Inside control band |
| Pre-push | 13,987.1 / 13,905.4 / 14,334.5 | 14,027.9 / 14,084.8 / 14,315.7 | Inside control band |
| SessionStart | 332.4 / 319.0 / 328.7 | 323.2 / 343.7 / 313.1 | Outside control band |
| Guard | 35.7 / 36.1 / 32.5 | 34.1 / 33.8 / 38.1 | Inside control band |
| Guard sibling | 42.7 / 40.8 / 45.9 | 40.3 / 39.7 / 41.9 | Inside control band |

SessionStart's second timed run added 20.5 ms against a 15.6 ms band. The repeat used the tool's default five counted runs and the best of 40 timed samples per side in each of two runs. Its minimum calls were 197,427 base, 197,576 head, and 197,475 control. The 149-call increase was within the tool's 230-call noise allowance. Strict counts stayed equal. All 258 repeat endings reported `Gates: ok.` Both measurements omit the network update.

| SessionStart repeat | CPU base / head / control (ms) | Head − base (ms) |
| --- | --- | ---: |
| Run 1 | 292.3 / 300.7 / 307.0 | +8.4 |
| Run 2 | 278.7 / 301.0 / 300.2 | +22.3 |

The largest control gap was 21.5 ms. The second run exceeded it. The per-function profile found the same 29 added file-listing calls in both samples. SessionStart lists the installed pack before it rejects YAML as an input to the handwritten source-size limit. The other changes in call counts varied with the live process table and subprocess polling, including between the two copies of base.

| File | Functions | Repeated increase |
| --- | --- | ---: |
| `.hooks/gate_config.py` | `regular_file`, including `lstat` | +2 |
| `.hooks/project_files.py` | `sized_source`, including `endswith` | +2 |
| Python `pathlib/__init__.py` | `Path.__new__`, `PurePath.__init__`, `__truediv__`, `_parse_path`, `_raw_path`, `_tail`, `name`, `with_segments` | +2, +7, +1, +3, +2, +1, +1, +1 |
| Python `posixpath` | `_get_sep`, `join` | +2, +5 |

### Hook comparison after the SessionStart repair

The new regression failed on the assertion that SessionStart leaves the rule pack out of file-type checks. The oversized source and invalid exception were still rejected before the fix. The repair passed 81 focused file-length, gate, and basic-mode cases. Eight final send-limit cases passed with the expanded seeded controls. The pinned Python type check reported zero diagnostics.

The default `hook_work.py --base origin/develop` used five counted samples per side and two timed rounds. Its strict counts matched per entry. Stop reached its quick gate and pre-push reached security and both secret gates.

| Entry | Calls base / head / control | Call noise | Head − base |
| --- | --- | ---: | ---: |
| Stop | 942,528 / 928,780 / 942,528 | 16 | −13,748 |
| Pre-push | 34,172,423 / 34,158,653 / 34,172,401 | 111 | −13,770 |
| SessionStart | 197,909 / 194,029 / 197,837 | 294 | −3,880 |
| Guard | 4,899 / 4,899 / 4,899 | 0 | 0 |
| Guard sibling | 8,529 / 8,529 / 8,529 | 0 | 0 |

| Entry | Run 1 CPU base / head / control (ms) | Run 2 CPU base / head / control (ms) | CPU verdict |
| --- | --- | --- | --- |
| Stop | 4,755.6 / 4,720.3 / 4,709.5 | 4,822.3 / 5,091.4 / 5,042.9 | Inside control band |
| Pre-push | 13,461.3 / 13,296.9 / 13,309.3 | 13,579.4 / 13,238.9 / 13,236.5 | Inside control band |
| SessionStart | Discarded | Discarded | One base timing sample cleaned up an idle broker and differed from the counted run. |
| Guard | 31.2 / 32.0 / 30.9 | 31.2 / 31.5 / 31.1 | Outside control band |
| Guard sibling | 38.9 / 38.2 / 37.9 | 39.4 / 37.3 / 35.6 | Inside control band |

The focused rerun used five counted samples per side and two rounds of 40 timed samples per side. All 258 SessionStart endings reported `Gates: ok.` The 258 guard endings exited normally. Both entries passed the call and CPU limits on the same base and head.

| Entry | Calls base / head / control | Call noise | Round 1 CPU base / head / control (ms) | Round 2 CPU base / head / control (ms) |
| --- | --- | ---: | --- | --- |
| SessionStart | 197,075 / 193,253 / 197,095 | 160 | 266.1 / 279.2 / 287.5 | 281.6 / 279.7 / 277.3 |
| Guard | 4,899 / 4,899 / 4,899 | 0 | 29.1 / 30.1 / 29.8 | 30.9 / 29.6 / 29.7 |

A second focused SessionStart run on the same base and head also passed. All 258 raw endings reported `Gates: ok.` It used 197,487 base, 193,561 head, and 197,467 control calls, with 206 calls of noise. CPU was 288.1 / 282.6 / 288.7 ms and 287.0 / 273.4 / 282.7 ms. The two clean comparisons saved 3,822 and 3,926 calls at head, with all strict counts equal.

### Hook confirmation after the CI setup refactor

The final code ran all entries against develop. All 792 raw endings matched the intended hook outcome. The call verdict passed on every entry, with equal minimum strict counts. SessionStart and both guard inputs passed both CPU rounds with 40 timing samples per side. Stop and pre-push used one timed sample per round in this confirmation and exceeded their bands in the first round. The standard-sample repeat below passed both entries.

| Entry | Calls base / head / control | Call noise | Round 1 CPU base / head / control (ms) | Round 2 CPU base / head / control (ms) |
| --- | --- | ---: | --- | --- |
| Stop | 942,528 / 928,780 / 942,528 | 8 | 4,678.0 / 5,272.3 / 5,051.8 | 5,141.8 / 5,084.3 / 4,926.6 |
| Pre-push | 34,172,412 / 34,158,699 / 34,172,434 | 48 | 12,586.9 / 13,323.4 / 12,482.0 | 12,794.8 / 12,643.7 / 12,653.4 |
| SessionStart | 196,659 / 192,723 / 196,623 | 36 | 259.2 / 259.0 / 263.4 | 250.2 / 255.3 / 235.7 |
| Guard | 4,899 / 4,899 / 4,899 | 0 | 28.5 / 29.3 / 29.2 | 29.0 / 29.6 / 29.9 |
| Guard sibling | 8,529 / 8,529 / 8,529 | 0 | 35.0 / 36.1 / 34.7 | 32.1 / 32.2 / 35.8 |

The final Stop and pre-push repeat used one counted run and the best of three timed samples per side in each round. All 48 raw endings matched the intended hook outcome. Both entries passed counts and CPU. Develop advanced between the confirmations through a scaffold change outside the installed hook and rule inputs. The parent plan target stayed at the same revision.

| Entry | Calls base / head / control | Call noise | Round 1 CPU base / head / control (ms) | Round 2 CPU base / head / control (ms) |
| --- | --- | ---: | --- | --- |
| Stop | 942,528 / 928,780 / 942,528 | 0 | 4,984.2 / 4,404.9 / 4,694.1 | 4,677.2 / 4,515.5 / 4,551.5 |
| Pre-push | 34,172,476 / 34,158,701 / 34,172,401 | 75 | 12,971.5 / 13,017.7 / 12,900.5 | 13,247.7 / 13,295.7 / 13,064.2 |

### Default-sample hook confirmation after review fixes

The default comparison after the inline constructor, braced guard and reservation fixes passed the call and CPU limits on every entry. Imports, file opens, process starts and regex compiles matched per entry. All 846 raw endings matched their expected outcomes. The later `waitUntil` receiver change is in the CI-only Semgrep pack and passed the exact scanner proof.

| Entry | Calls base / head / control | Call noise | Round 1 CPU base / head / control (ms) | Round 2 CPU base / head / control (ms) |
| --- | --- | ---: | --- | --- |
| Stop | 942,524 / 928,783 / 942,524 | 29 | 4,902.1 / 4,789.8 / 4,833.2 | 4,926.2 / 4,793.5 / 5,043.8 |
| Pre-push | 34,172,397 / 34,158,688 / 34,172,406 | 99 | 13,408.9 / 13,311.1 / 13,186.6 | 12,998.5 / 13,231.4 / 12,828.4 |
| SessionStart | 197,431 / 193,509 / 197,391 | 196 | 294.1 / 294.8 / 296.7 | 304.0 / 299.4 / 303.2 |
| Guard | 4,899 / 4,899 / 4,899 | 0 | 27.7 / 30.5 / 30.5 | 28.5 / 31.0 / 30.3 |
| Guard sibling | 8,529 / 8,529 / 8,529 | 0 | 41.8 / 40.8 / 41.2 | 39.5 / 38.9 / 38.1 |
