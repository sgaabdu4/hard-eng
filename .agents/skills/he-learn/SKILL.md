---
name: he-learn
description: Prevent verified repeated failures, run the task-end retro and preserve lasting decisions in terse ADRs. Use at every task end to run the retro, and when failures recur, a bug is found on the base branch, prevention needs strengthening, or accepted decisions and steering need durable capture; outside the retro, skip one-off fixes to unmerged work and routine task updates.
---

# Hard Eng Learn

- Input = current task + observed attempts/results or explicit decision/steering; reuse its authorization + participation mode. Hook checkpoints request judgment only; they do not prove recurrence, cause or cross-project/global edit authority.
- Outcome = verified prevention at its narrowest owner, an applicable decision record, or an explicit no-op/blocker. Keep proof + pending work in the same plan; no learning ledger or new task status. Existing tests/docs that already preserve the lesson need no duplicate record.

```mermaid
flowchart TD
  E[Current evidence] --> T{What changed?}
  T -->|Repeated failure| R[Research: confirm common cause]
  T -->|Escaped bug| P
  T -->|Lasting decision or steering| A[Decision capture]
  T -->|Task end| RT[Retro: sort each item; plan Retro line]
  T -->|No durable gap| N[Continue without new files]
  RT -->|Prevention needed| P
  RT -->|None or outside cause| D
  R --> P[Repair cause and existing deterministic prevention]
  P --> L{Adequate executable prevention?}
  L -->|Yes| V[Original failure + nearby valid case]
  L -->|No; limitation demonstrated| S[Writing Great Skills: smallest procedural repair]
  S --> V
  A --> U[Check authority, applicability and future retrieval]
  V --> U
  U --> D[Record actual result; resume current stage]
  click R "../research/references/troubleshooting.md"
  click A "references/decisions.md"
  click S "../writing-great-skills/SKILL.md"
  click V "../he/references/testing.md"
```

## Repeated failure → prevention

- Recurrence = per [troubleshooting](../research/references/troubleshooting.md), requiring distinguishing evidence before another retry. A first confirmed false-pass or protected-boundary defect still warrants immediate repair at its owner.
- Escaped bug = base-branch defect (user report, revert or failing base check) that passed its PR gates. Learn starts on first sighting. Name the gate that should have caught it (test, type, lint, E2E or ship check) and add a case there that fails before the fix (if already merged, run it on the pre-fix revision; state a gap only if unrunnable). No gate can catch it → explain in the plan, then apply Skill below.
- Repeat signal = the Stop hook counts each failed check in `.hard-eng/failures.json` (failing lines, numbers masked) and names a second sighting as a repeat; treat it as recurrence evidence, not proof of one cause.
- Same cause = before a fix, search for earlier fixes of this cause and every other place it can occur; fix them together and record them on the plan's `Same cause:` line. `check` fails a Ready plan or a changed Complete plan without it.
- Preference = remove the cause → repair existing invariant/type/test/checker/lint/hook/CI → add the smallest missing deterministic check. Reuse project-native tools. A new script needs repeated fragile logic or a required boundary existing commands cannot check; no checker per incident.
- Proof = violating case fails before repair and passes after; nearby valid case stays valid. Place the check where recurrence hits, keep required gates, name coverage limits, inspect command output and never weaken checks.
- Skill = last resort for the part executable prevention cannot adequately cover. State that limitation from evidence; reuse/repair an existing skill before adding one. Follow [Writing Great Skills](../writing-great-skills/SKILL.md), including its [repair route](../writing-great-skills/references/repair.md). Canonical location = `.agents/skills/<name>/SKILL.md`; only needed references/scripts belong beside it.
- Attribution = give each tried fix one verdict against the original failure: helped, hurt, no effect or confounded. Confounded = several changes in one run, or one run alone behind the difference. Keep a lesson only from helped fixes; narrow a confounded one to what the evidence shows, or record nothing. Write the trigger as the shape of the situation, not one task's facts.
- Behavioral proof = exercise the original request + nearby valid/non-trigger case. Material trigger, authority, action-order or completion changes need actual agent execution; wording/metadata checks alone do not suffice. Verify future consumers reach the rule when relevant. Failed/unknown proof stays unfinished; never promise universal non-recurrence.

## Retro

- When = every task end, before its plan is Complete. Retro line = each item → its row's prevention, named as `path::test`, a rule ID, a step, an issue link, a freshness hold or `None — <reason>`. No item → `None — no failed check or correction`.
- Items = each failed check (Stop hook, local run, pre-push, CI) and each user or review correction in the task, including ones fixed at once.
- Sort each item into every row that fits. In a project that installed Hard Eng, a prevention that would edit a file Hard Eng installed (`.hooks/`, its skills except `trello-coordinator/`) goes to the Hard Eng fault row instead.

| Item | Prevention |
| --- | --- |
| Hard Eng fault: a Hard Eng check, hook, skill or setup was wrong or missing | Tell the user; if approved, file a Hard Eng issue per AGENTS.md's broken Hard Eng rule; still fix the project in this task |
| Ran too late: an existing check first ran at push or CI | The check is a test, analyzer or lint for the touched files (HE Build's focused checks) → fix the worker brief or plan step that skipped it, and name that step. Otherwise → Hard Eng fault row. Never add it to the Stop hook |
| Mechanical: pattern, banned API, file place, size, shape | Deterministic check at its owner: an existing lint or check rule first, else the smallest new one; never one checker per incident |
| Judgement: a defect only a reviewer can find | Add or sharpen one project `REQ-` rule in `docs/requirements.md`, which review applies; name its ID. In Hard Eng itself, the owner is [Code Review's review method](../code-review/references/review.md) |
| Outside cause: outage, upstream release | None + the reason, or a freshness hold on the broken release (the freshness gate's `holds`, in [gates](../he/references/gates.md)) |

- A retro item caused by a second copy of a rule, value or type → merge it into its one owner here and record it on the plan's `Single source:` line (which says what to do if it cannot merge).
- Unexpected slowness ([HE-SLOWNESS-BUG](../he/references/requirements.md#he-slowness-bug)) → diagnose via [troubleshooting](../research/references/troubleshooting.md), measure before/after, and land the deterministic fix (or record lasting limits in an [ADR](references/decisions.md) or active plan); no separate notes file.

## Apply + continue

- Decisions/steering = [terse ADR capture](references/decisions.md). Matching accepted ADRs are shown by the Stop hook; still read applicable ones before applying a past lesson; current user instructions + verified applicability govern. A code/decision conflict may be a product regression, not stale documentation.
- Scope = authorized local prevention continues via [HE Build](../he-build/SKILL.md) with affected checks; post-ship edits need fresh proof + authorized [HE Ship](../he-ship/SKILL.md). Toolkit/global/cross-project edits need existing authority.
- Progress = fix risk at the affected stage; learning does not seize unrelated work. No useful durable gap → no new artifact. Missing evidence/authority → retain the concrete next action in the existing plan. A checkpoint, ADR or skill is never a substitute for implementation and proof.
