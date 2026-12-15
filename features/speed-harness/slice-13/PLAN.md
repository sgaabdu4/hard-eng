# Slice 13 — Send limits in visible scheduled handlers

Status: Complete
Parent: features/speed-harness/PLAN.md

## Outcome + scope

HE-SEND-LIMIT stays guidance. Loading the proposed Appwrite email rule in the ordinary security scan added 790,985 pre-push calls against 111 calls of control noise. The CI-only placement still added 52 Stop calls against four calls of noise. The guidance remains review-only, including whether code runs unattended in production and which requests a provider bills.
Journeys: N/A — the evaluation scanned source files and delivered no messages.

## Sources + coverage

Sources: [Parent plan](../PLAN.md) and [send-limit ticket](../wayfinder/send-limit-check.md), both read in full.
Reviewer: A second reader found 14 gaps in the Draft. The coordinator used those findings to set the timing limits and expand the scratch candidate's coverage, then ruled that the call increase ends the detector work.
Deliverables: None

- Visible scheduler and queue handlers: In scope — Compare the direct Appwrite email candidate with base through the existing Semgrep invocation
- Deployment, provider, and indirect sends: In scope — Record the installed-tree finding counts and the forms left to review
- Registry, gate-debt, and update rollout: In scope — Close with the step plan alone in the branch delta

The scheduler-in-code draft found 0 true and 0 false findings in 26 installed trees. Precision is unmeasured. This pattern would guard future code.

| Draft pattern | True | False | Disposition |
| --- | ---: | ---: | --- |
| Scheduler in code, including `Deno.cron`, scheduled and queue listeners, and Workers scheduled and queue methods | 0 | 0 | Keep as guidance. The direct Appwrite email candidate exceeded the pre-push call limit. |
| Appwrite `createPush` with `ID.unique()` | 0 | 3 | Decline. Two caps were in callers. One send was reached only by a person-started command. |
| Appwrite `createEmail` with `ID.unique()` in a config-linked handler | 1 | 0 | Keep as guidance. The true hit required a cross-repository join. |
| Generic `messages.create` as SMS | 0 | 1 | Decline. It matched a billed LLM call with a stored attempt cap. |
| Appwrite SMS, other email and push SDKs, chat, direct provider URLs, and Python forms | 0 | 0 | Keep as guidance. The ticket measured no precision for these forms. |

The ticket found indirect sends in two installed projects and attributed no draft-rule findings to them. Appwrite config linked six of twelve schedules to same-tree source. Supabase config linked zero of three jobs.

## Repository context

Owners: [prepare_command](../../../.hooks/gate_runner.py) invokes [semgrep_options](../../../.hooks/hot_paths.py) for the security gate. That path explicitly loads and rewrites the performance pack. The final trial appended a rule requiring the literal `createEmail` and used that same invocation. [scan_findings](../../../.hooks/scan_findings.py) would report the file, line, rule ID, and diagnostic. [requirement_registry](../../../.hooks/requirement_registry.py) reads `Proof:` lines and requires a registered proof for a checked HE rule.
Same cause: N/A — this slice evaluated a proposed check and closed it at the existing speed limit.
Single source: [requirements.md](../../../.agents/skills/he/references/requirements.md#he-send-limit) owns HE-SEND-LIMIT. The existing registry and Semgrep packs contain no checked HE-SEND-LIMIT rule.

For a future check, [scaffold_files](../../../.hooks/update.py) would ship the pack and [changed_gate_keys](../../../.hooks/update_gates.py) would mark security as affected. [update-pr](../../../.hooks/update_pr.py) runs the candidate release's `adopt --update` before publishing. [debt](../../../.hooks/debt.py) records findings by rule ID, path, and source text. [debt_update](../../../.hooks/debt_update.py) rescans to verify the recorded debt. Under HE-DEBT-SHRINK-ONLY, existing findings become debt during adoption, fixes shrink the record, and a new finding beyond that record fails. An invalid scan still fails on its own.

## Decisions + authorization

Blockers: None. The coordinator decided to close the slice with measured evidence and owns the parent update.
Authority: The coordinator authorized trials of the combined rule and the CI-only placement. Shipping required acceptable hook counts and CPU, plus acceptable CI timing for the CI-only placement. The failed Stop count settles the decision.

## Acceptance + steps

- [x] Logic: Compare the direct Appwrite email candidate with base through the existing Semgrep invocation in the standard pre-push case that reaches security. Record the counts and CPU. Apply the agreed call limit and retain send-limit guidance when the candidate exceeds it. → N/A — measured by the native `hook_work.py` comparison below.
- [x] Logic: Record two forced cold scans per side on Hard Eng and three installed trees. Keep the four target sets, timing spread, and findings comparable. → N/A — matched full-tree security scans below.
- [x] Logic: Measure the CI-only placement through every hook entry and two forced security-gate runs per side in CI mode. Read each raw hook ending and account for scanner retries when interpreting the timing. → N/A — hook comparison and CI samples below.
- [x] Logic: Record the installed-tree finding counts and the forms left to review. List the protections covered by the retired red tests. Close with the step plan alone in the branch delta. → N/A — the ticket, original failing assertions, and final Git delta provide the proof.

## Baseline + execution

Result: Passed
Evidence: The scoped Draft check at the rebased parent passed both file and commit secret scans. The parent delta since develop contained documentation only, so no package check applied. The earlier full Draft check timed out at 1,800 s with pytest at 88%. Secrets-history flagged a fixture key on a ref outside that branch point's history. Its security gate passed in 13.595 s using the warm slice 7 cache, with 890 saved passes and seven scanned targets. Seven performance tests and four focused starting cases passed. The full check remained incomplete.
Execution: The coordinator authorized scratch timing before hook work. The earlier extra-config trial breached the scan spread. The combined rule then failed the pre-push call limit. The CI-only trial used the same scanner invocation and kept the pack out of local checks. Its Stop count still exceeded the limit. Both candidates and their tests were removed from the final delta.

## Risks + recovery

- Zero findings across the installed trees leave the precision of any future detector unmeasured. Start from a real use and measure against the installed baseline again.
- The cold scan had substantial run-to-run variation. Installed 1 exceeded its base-only CPU spread. The pre-push call count gives the decisive comparison.
- Identical send lines in one file can share a debt fingerprint. The existing format represents those lines as a count if a future check is adopted.

## ux_reference

N/A — this evaluation has no screen or user-facing diagnostic change.

## Verification

Result: Passed
Evidence: The pinned Semgrep 1.187.0 scratch candidate found the exact 25 expected locations across 25 synthetic inputs with zero scan errors. The native timing comparison rejected the candidate under the agreed call threshold. The accepted result is retention of the existing guidance.
E2E: N/A — this evaluation changes no app journey.
Real service: N/A — the scanner reads source and calls no delivery provider.
AI calls: N/A — the evaluation changes no AI or paid-media calls.
Retro: Extra-config timing breached the spread → compare the candidate in the existing invocation and require native hook counts before wiring a rule. The combined and CI-only candidates breached hook call limits → keep guidance and retain the counts. The session summary missed the refused gate configuration → read the raw endings when judging the comparison.
Delivery target: PR
Delivery: Local evidence for the coordinator's parent update. A standalone implementation PR is unnecessary.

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

### CI-only follow-up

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

The six tests in the slice's proposed `tests/test_send_limits.py` failed at their intended assertions in 149.91 s. The detector, those tests, and their fixtures have no role in the guidance-only outcome.

The retired CI-only selection test protected the local exclusion, pre-push exclusion, and JavaScript or TypeScript requirement on both CI services.

| Retired test | Assertion line | Protection it provided |
| --- | ---: | --- |
| `test_the_security_gate_reports_only_unbounded_unattended_email[deno-cron]` | 80 | Flag both cron argument forms and distinguish a stored-count guard from a process-local count. |
| `test_the_security_gate_reports_only_unbounded_unattended_email[listeners]` | 80 | Flag scheduled and queue listener sends and leave the fetch listener clean. |
| `test_the_security_gate_reports_only_unbounded_unattended_email[worker]` | 80 | Flag Workers scheduled and queue sends and pass the capped worker. |
| `test_the_security_gate_reports_only_unbounded_unattended_email[near-misses]` | 80 | Require a finding from the positive control alongside clean out-of-scope sends. |
| `test_a_send_limit_finding_can_be_recorded_as_gate_debt` | 92 | Record an emitted Semgrep finding as gate debt. |
| `test_send_limit_has_a_registered_check` | 98 | Require a checked registry entry for HE-SEND-LIMIT. |
