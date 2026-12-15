# Slice 13 — Send limits in visible scheduled handlers

Status: Draft
Parent: features/speed-harness/PLAN.md

## Outcome + scope

Add a narrow HE-SEND-LIMIT check for direct Appwrite email calls in visible JavaScript or TypeScript scheduler and queue handlers. Keep deployment, provider billing, and indirect sends under the existing guidance.
Journeys: N/A — this is a static security gate. The fixtures are scanned as text and send no messages.

## Sources + coverage

Sources: [Parent plan](../PLAN.md), read in full; [send-limit ticket](../wayfinder/send-limit-check.md), read in full
Reviewer: Pending — the parent assigns a fresh verifier after build. This stage has no independent reader result.
Deliverables: None

- Visible scheduler and queue handlers: In scope — A directly scheduled email with a new ID and no stored count read fails the security gate at the send line.
- Stored counts and near misses: In scope — Capped sends and the ticket's near misses produce no send-limit finding in a scan that also finds a known bad send.
- HE-SEND-LIMIT: In scope — The registry marks HE-SEND-LIMIT checked and the deployment and provider limits stay in its guidance.
- HE-DEBT-SHRINK-ONLY: In scope — An existing send-limit finding is recordable security-gate debt.
- Scheduler pattern precision: Open — Should the narrow scheduler-in-code rule ship with zero observed matches across the 26 installed trees?

The counts are from the draft rules on 26 installed trees. The proposed narrower rule has fixture proof pending. There was no scheduler-in-code send in those trees, so the ticket cannot estimate precision for that rule.

| Draft pattern | True | False | Disposition |
| --- | ---: | ---: | --- |
| JavaScript or TypeScript `Deno.cron` with three or four arguments, `scheduled` or `queue` listeners, and Workers default-export `scheduled` or `queue` methods | 0 | 0 | Recommend the Appwrite email subset of each form, with synthetic tests and a fresh scan before review. The ticket did not distinguish a count for each form because all had zero hits. |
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

Blockers: Should the narrow scheduler-in-code rule ship with zero observed matches across the 26 installed trees? Recommend shipping only the Appwrite email subset if the pinned engine proves the fixtures and the candidate scan and gate timing pass. If that evidence is insufficient, wait for a first real use. The sources-only reader is also pending.
Handoff: Clarification
Authority: The parent authorizes the slice in its own PR. This handoff covers the Draft and red tests. Rule, hook, and registry work waits for the coordinator's decision and shared-file order.

## Acceptance + steps

- [ ] Logic: A directly scheduled email with a new ID and no stored count read fails the security gate at the send line. The rule names HE-SEND-LIMIT. Cover both `Deno.cron` signatures, scheduled and queue events, and both Workers methods. → `tests/test_send_limits.py::test_the_security_gate_reports_only_unbounded_unattended_email` cases `deno-cron`, `listeners`, and `worker`.
- [ ] Logic: Capped sends and the ticket's near misses produce no send-limit finding in a scan that also finds a known bad send. A process-local counter still fails. Cover both stored-count reads, a persisted dedupe claim, a caller ID, caller-capped push, the request-only push, the capped LLM call, config-only email, an injected sender, and a constant provider URL. An ordinary object with a method named `queue` also stays clean. → `tests/test_send_limits.py::test_the_security_gate_reports_only_unbounded_unattended_email` cases `deno-cron`, `worker`, and `near-misses`.
- [ ] Logic: The registry marks HE-SEND-LIMIT checked and the deployment and provider limits stay in its guidance. The registry proof exercises the real gate finding. The pattern table accounts for each shipped or declined form. → `tests/test_send_limits.py::test_send_limit_has_a_registered_check`, `tests/test_rule_proofs.py::test_each_checked_rule_check_fails_its_fixture`, and the rule-text review of the [send-limit ticket](../wayfinder/send-limit-check.md) against the final pack and guidance.
- [ ] Logic: An existing send-limit finding is recordable security-gate debt. A scaffold change to the pack selects the security gate during adoption. The update records old findings, later adoption drops fixed debt, and a new finding still fails. → `tests/test_send_limits.py::test_a_send_limit_finding_can_be_recorded_as_gate_debt`, `tests/test_debt_update.py::test_a_release_that_changes_only_hard_engs_semgrep_rules_changes_each_security_gate`, `tests/test_debt_update.py::test_update_pr_folds_the_new_release_scan_into_the_update_commit`, and `tests/test_debt.py::test_old_findings_pass_new_ones_fail_and_fixed_ones_must_be_dropped`. The parent owns the sealed update dry run.

## Baseline + execution

Result: Pending
Evidence: Four focused starting cases passed in `python -m pytest -q`. They covered the existing shipped files, change detection for both bundled packs, and recording before update publication. The parent records its passed baseline. The slice's full baseline is pending.
Execution: One implementation builder and a fresh verifier, as in the [parent](../PLAN.md). Start with the red tests. After the coordinator resolves the open question, add the pack and its gate wiring. Sequence registry and requirement edits after the shared-file changes from slices 6 and 11. Verify the scan and adoption before review. Run the Writing Great Skills Reader and both agent judge cases for changed rule text. Run the actual hook measurements and the parent gate comparison before `challenge`.

## Risks + recovery

- A name resembling a count could mask a bad send. Match a visible stored read or dedupe guard in the handler. The local-counter fixture checks that a name alone is insufficient.
- The draft used generic SDK method names and object methods that can also appear outside workers. Bind Appwrite calls to the SDK and require a visible scheduler form. A real false finding takes that pattern out of the blocking pack.
- A sibling pack can ship without being loaded, or add scan time. Exercise the real security command and confirm the pack on a sealed copy. Record added gate time on matched inputs. Preserve HE-DEBT-SHRINK-ONLY and keep the parent rollout check pending until the sealed update is verified.

## ux_reference

N/A — only the existing security gate and its finding text change.

## Verification

Result: Pending
Evidence: `plans.plan_stage` returned `Draft`. All eight acceptance test references resolved. `python -m pytest -q --basetemp <scratch> tests/test_send_limits.py` exited 1 in 149.91 s. The four scanner cases failed at line 80 with no expected finding. The debt case failed at line 92 with no recorded finding. The registry case failed at line 98 with `guidance` instead of `check`. Ruff lint and format passed for the test. Build must run the named tests, shipped-pack validation, and candidate scan. Compare cold and seeded warm gate times on matched inputs. Record the candidate findings and `hook_work.py` verdicts before review.
E2E: N/A — no app or channel journey changes. The tests run real Semgrep through the security command, and the parent provides the installed update dry run.
Real service: N/A — the scanner reads fixture source and calls no delivery provider.
AI calls: N/A — no AI or paid-media call changes.
Retro: Pending — fill after the build proof.
Delivery target: PR
Delivery: Pending — the parent sets the PR destination. This handoff is local.
