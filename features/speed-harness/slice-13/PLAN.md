# Slice 13 — Send limits in visible scheduled handlers

Status: Draft
Parent: features/speed-harness/PLAN.md

## Outcome + scope

Add a narrow HE-SEND-LIMIT check for direct Appwrite email calls in visible JavaScript or TypeScript scheduler and queue handlers. Keep deployment, provider billing, and indirect sends under the existing guidance.
Journeys: N/A — this is a static security gate. The fixtures are scanned as text and send no messages.

## Sources + coverage

Sources: [Parent plan](../PLAN.md), read in full; [send-limit ticket](../wayfinder/send-limit-check.md), read in full
Reviewer: A second reader found 14 gaps in the Draft. The coordinator ruled on the scan gate, handler forms, SDK binding, guard, exclusions, and debt proof. This plan records those rulings. The expanded tests and rule are pending.
Deliverables: None

- Visible scheduler and queue handlers: In scope — An uncapped direct Appwrite email fails at the exact file and line
- Stored counts and near misses: In scope — A guard passes when an `if` condition in the same handler holds an awaited call before the send and returns, throws, or skips the send.
- HE-SEND-LIMIT: In scope — The registry marks HE-SEND-LIMIT checked and its proof names this check and fixture.
- HE-DEBT-SHRINK-ONLY: In scope — An update runs the pack and records an old finding under its exact gate-debt key.
- Scan cost: In scope — Measure scan cost before changing hooks.

The scheduler-in-code draft found 0 true and 0 false findings in 26 installed trees. Precision is unmeasured. The check guards future code.

| Draft pattern | True | False | Disposition |
| --- | ---: | ---: | --- |
| JavaScript or TypeScript `Deno.cron` with three or four arguments, `scheduled` or `queue` listeners, and Workers default-export `scheduled` or `queue` methods | 0 | 0 | The coordinator approved the direct Appwrite email subset. Extended handler forms need fixture proof. The ticket has no separate precision estimate for any form. |
| Appwrite `createPush` with `ID.unique()` | 0 | 3 | Decline. Two caps were in callers. One send was reached only from a person-started command. |
| Appwrite `createEmail` with `ID.unique()` in a config-linked handler | 1 | 0 | Keep as guidance. The alarm hit required a cross-repository join. |
| Generic `messages.create` as SMS | 0 | 1 | Decline. It matched a billed LLM call with a stored attempt cap. |
| Other email, Appwrite SMS, other push, chat, direct provider URLs, and Python forms | 0 | 0 | Defer these unmeasured forms. The draft's Dart config forms also stay guidance. |

Appwrite config linked six of twelve schedules to source in the same tree. Supabase config linked zero of three jobs. The other recorded limits include caller-supplied IDs, a stored dedupe flag, injected senders, and provider URLs passed through constants.

## Repository context

Owners: [prepare_command](../../../.hooks/gate_runner.py) invokes [semgrep_options](../../../.hooks/hot_paths.py). The security path adds the shipped performance pack explicitly. It does not load sibling packs by discovery. Add `.agents/skills/he/semgrep/send-limit.yaml` beside it and wire it into the same Semgrep process with the existing source and generated-file scope. Preserve the existing language, package, report, and cache behavior. The pack message names HE-SEND-LIMIT. [scan_findings.semgrep_findings](../../../.hooks/scan_findings.py) prints the path, line, rule ID, and message from the JSON report. [requirement_registry](../../../.hooks/requirement_registry.py) classifies the entry by its `Proof:` line and requires a `RULE_PROOFS` row for a checked HE rule. The registry proof fixture uses the real check as [test_rule_proofs](../../../tests/test_rule_proofs.py) requires. A sibling pack also updates the explicit shipped-file expectation in [test_semgrep_rule_check](../../../tests/test_semgrep_rule_check.py).
Same cause: N/A — this adds a new check for an existing guidance rule. The existing Semgrep gate and update debt already cover the reporting and recording paths.
Single source: [requirements.md](../../../.agents/skills/he/references/requirements.md#he-send-limit) owns the requirement and guidance. The new pack owns matching and its diagnostic. Searched the existing [Semgrep packs](../../../.agents/skills/he/semgrep/) and the registry for an existing HE-SEND-LIMIT check. The current entry is guidance and no rule duplicates it.

Rollout uses the existing release path. [scaffold_files](../../../.hooks/update.py) includes shipped skill files. [changed_gate_keys](../../../.hooks/update_gates.py) treats the Semgrep folder as an input to each security gate. [update-pr](../../../.hooks/update_pr.py) sees the waiting record and runs the candidate release's `adopt --update` before publishing. The security gate produces ordinary Semgrep gate debt in `hard-eng.debt.json`. [debt](../../../.hooks/debt.py) fingerprints the rule ID, path, and source text. A valid old finding is folded into the update instead of blocking it. CI [rescans](../../../.hooks/debt_update.py) and checks the record. Later `adopt` drops fixed lines, and the gate rejects any new finding beyond the record. An invalid scan still fails under the existing scanner checks.

## Decisions + authorization

Blockers: The scan-cost trial exceeded the run spread on Hard Eng's tree. The coordinator must rule on the measured slowdown before build resumes. Slices 6, 9, and 11 must land before work starts in the shared files.
Handoff: Approval
Authority: The parent authorizes the slice in its own PR. The coordinator approved the direct Appwrite email scope and required the scan-cost gate before hook work. Rebase after slices 6, 9, and 11 land, before editing `.hooks/hot_paths.py`, `.hooks/requirement_registry.py`, or `requirements.md`.

## Acceptance + steps

- [ ] Logic: Measure scan cost before changing hooks. Run two forced base scans and two forced head scans on Hard Eng's tree and on each of three installed trees using matched inputs and the pinned engine. Compare the CPU and wall-time delta against the run spread. Any slowdown beyond the spread or any timeout stops the slice and goes to the coordinator with the numbers. → N/A — the paired Semgrep timing run records the samples, matched targets and findings, and thresholds.
- [ ] Logic: An uncapped direct Appwrite email fails at the exact file and line with the rule ID `send-limit-code-scheduled-js` and the HE-SEND-LIMIT diagnostic. Use one fixture per scheduler form with capped and uncapped cases in JavaScript and TypeScript. Include both cron signatures, inline and same-file named callbacks, scheduler and queue listeners, Workers methods and property arrows, a named object exported as default, a TypeScript `satisfies ExportedHandler<Env>` export, and same-file `waitUntil` calls. Ship `WorkerEntrypoint` and `self.addEventListener` only if pinned Semgrep finds the intended sends without false hits on their fixtures. Otherwise list those forms in guidance. A Workers `fetch` sibling stays clean and each scheduler method is judged on its own. → Expand `tests/test_send_limits.py::test_the_security_gate_reports_only_unbounded_unattended_email`.
- [ ] Logic: Bind the send and fresh ID to the Appwrite SDK. Test bare, npm versioned and URL specifiers for `node-appwrite` or `appwrite`, plus `require`, a namespace import, an ID alias, a precomputed unique ID, and object shorthand. → Expand `tests/test_send_limits.py::test_the_security_gate_reports_only_unbounded_unattended_email`.
- [ ] Logic: A guard passes when an `if` condition in the same handler holds an awaited call before the send and returns, throws, or skips the send. Test `await overLimit()` and an awaited Redis increment compared with a cap. An unrelated read, a read after the send, and a plain in-memory lookup each fail. The uncapped push and `messages.create` fixtures prove the declined shapes stay clean. Config-only, indirect, and provider-dependent sends stay guidance. → Expand `tests/test_send_limits.py::test_the_security_gate_reports_only_unbounded_unattended_email`.
- [ ] Logic: The pack follows `performance.yaml` through the existing rewrite for test, fixture, generated and `dist/` exclusions. Hard Eng's test fixtures stay clean in its security scan. A tree with no JavaScript or TypeScript skips the pack. → Extend `tests/test_send_limits.py::test_the_security_gate_reports_only_unbounded_unattended_email` with scope cases and run `tests/test_semgrep_rule_check.py::test_semgrep_checks_each_shipped_rule_file_with_its_own_engine`.
- [ ] Logic: The registry marks HE-SEND-LIMIT checked and its proof names this check and fixture. Deployment and provider guidance and the ticket dispositions are review-only. → `tests/test_send_limits.py::test_send_limit_has_a_registered_check`, `tests/test_rule_proofs.py::test_each_checked_rule_check_fails_its_fixture`, and the rule-text review.
- [ ] Logic: An update runs the pack and records an old finding under its exact gate-debt key. Run the pack through the `hard-eng-rules.` temp-copy path for a stable report ID. `adopt --update` records the finding, `judge_update` verifies it, later adoption drops a fixed finding, and an added finding fails. → Extend `tests/test_send_limits.py::test_a_send_limit_finding_can_be_recorded_as_gate_debt`. `tests/test_debt_update.py::test_update_pr_folds_the_new_release_scan_into_the_update_commit` covers publication ordering. The parent owns the sealed update dry run.

## Baseline + execution

Result: Pending
Evidence: Four focused starting cases passed in `python -m pytest -q`. They covered the existing shipped files, change detection for both bundled packs, and recording before update publication. The parent records its passed baseline. The slice's full baseline is pending.
Execution: One implementation builder and a fresh verifier, as in the [parent](../PLAN.md). Await the coordinator's timing ruling. When the scan-cost gate and shared-file prerequisites pass, rebase, expand the red tests, add the pack, and wire the gate. Verify the scan and adoption before review. Run the Writing Great Skills Reader and both agent judge cases for changed rule text. Run the actual hook measurements and the parent gate comparison before `challenge`.

## Risks + recovery

- A name resembling a count could mask a bad send. Require a guard in the handler before the send. The fixtures distinguish that guard from a read with no comparison or a process-local count.
- The draft used generic SDK method names and object methods that can also appear outside workers. Bind Appwrite calls to the SDK and require a visible scheduler form. A real false finding takes that pattern out of the blocking pack.
- A sibling pack can ship without being loaded, or add scan time. Exercise the real security command and confirm the pack on a sealed copy. Record added gate time on matched inputs. Preserve HE-DEBT-SHRINK-ONLY and keep the parent rollout check pending until the sealed update is verified.
- Identical send lines in one path can share a debt fingerprint. Existing gate debt represents that fingerprint with a count. Keep the existing format and test the exact recorded key.

## ux_reference

N/A — only the existing security gate and its finding text change.

## Verification

Result: Pending
Evidence: `plans.plan_stage` returned `Draft` and the acceptance test references resolved. Before the reader's rulings, `python -m pytest -q --basetemp <scratch> tests/test_send_limits.py` exited 1 in 149.91 s. The four scanner cases failed at line 80 with no expected finding. The debt case failed at line 92 with no recorded finding. The registry case failed at line 98 with `guidance` instead of `check`. The debt case reproduced after its type fix. Ruff lint and format passed. Expanded red coverage is pending the timing ruling. Build must run the named tests, shipped-pack validation, and candidate scan. Compare cold and seeded warm gate times on matched inputs. Record the candidate findings and `hook_work.py` verdicts before build review.
E2E: N/A — no app or channel journey changes. The tests run real Semgrep through the security command, and the parent provides the installed update dry run.
Real service: N/A — the scanner reads fixture source and calls no delivery provider.
AI calls: N/A — no AI or paid-media call changes.
Retro: Pending — fill after the build proof.
Delivery target: PR
Delivery: Pending — the parent sets the PR destination. This handoff is local.

The pinned Semgrep 1.187.0 prototype trial used sealed, tracked JavaScript and TypeScript inputs with the same existing rules. Head added only the scratch email rule. Each sample started a fresh scanner process. On Hard Eng's 39 inputs, the two base runs used 6.394 and 6.260 s of CPU. The two head runs used 6.598 and 6.580 s. The mean increase was 0.262 s against a 0.134 s run spread. Base wall times were 22.429 and 20.239 s. Head wall times were 24.001 and 23.767 s, an increase of 2.550 s against a 2.190 s spread. Targets and findings matched. The first installed tree's first baseline took 497.775 s wall time and 229.947 s CPU for 1,245 targets. The remaining installed samples stopped after the Hard Eng threshold breach. This prototype predates the expanded reader scope.
