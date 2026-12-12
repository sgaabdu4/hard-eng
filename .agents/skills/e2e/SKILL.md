---
name: e2e
description: Prove real user journeys across browser, mobile, desktop, API and CLI surfaces using the project's existing test tools. Use for end-to-end verification, runtime UI review or requested visual proof.
---

# E2E

## Routes

Select by actual surface + explicit browser/device requirements. Reuse the project's runner, fixtures and fakes; no fake for an outside service → build one per [test design](../he/references/testing.md); missing runtime/connection → identify the needed capability before setup.

```mermaid
flowchart LR
  S{Surface} -->|Web UI| B[Existing browser E2E]
  B -->|Recorded proof needed| V[The runner's own video or trace of that test]
  S -->|Flutter + Riverpod| F[building-flutter-apps skill]
  S -->|Other Flutter| I[Existing Flutter integration + device tools]
  F -->|Recorded proof needed| G[Recorded proof: references/flutter.md]
  I -->|Recorded proof needed| G
  S -->|Native / React Native / desktop| N[Platform + device runner]
  S -->|API / worker / CLI / pure Dart| A[Real request / event / command boundary]
  click G "references/flutter.md"
```

OS-owned dialogs → platform control beyond the app tree. Browser exploration → durable regressions in existing tests. API/CLI journeys need UI runtime only when the journey includes it.

## Drive a browser

- A browser step or capture that is not part of the project's own browser tests → `python3 .hooks/hard-eng.py browser`. It installs agent-browser itself, so install or run no other browser tool.
- `browser --session S <step>` runs one plain step. `browser capture` writes whole-page images at 390, 768 and 1280 px. It adds red boxes, hides emails and phone numbers, and writes a record of measured findings next to each image. `python3 .hooks/hard-eng.py look [--plan <plan file>] <image>...` opens each image in the other agent CLI ([challenge](../code-review/references/challenge.md)) and judges it against the Usability rules. If that CLI is missing or fails, it uses a fresh session of this agent. Run it on the After images after the last commit. Put its block in the PR body before you run `challenge` and `ship --stage ready`. `browser signin` saves a sign-in for `--state`. It reads the username and password itself, from the environment or from the role's `env_file`. Never open, print or copy that file or those values.
- Every `browser` call needs `--session NAME`. Use one name for all the plain steps of one agent, and a separate name for each `capture` or `signin`. Never `close --all`. Close each session that you opened with plain steps. Idle sessions close after 5 minutes, and one checkout holds at most 4.
- Before the first call, read [the browser command](references/browser.md): capture limits, sign-in roles, and Codex and Linux setup.
- Web apps and PWAs → also apply [web resilience](references/web-resilience.md).

## Prove the journey

- Establish requested behavior, environment/build, actors, permissions and starting data. A reused server or app must run this checkout's current build. Exercise the real user path with stable semantic selectors and observable state waits.
- Choose the smallest cases covering the changed behavior and meaningful failures. Shared state needs independent writer/observer proof; persisted changes need source-of-truth readback. Cover denied/revoked access, retries or relaunch when the requirement depends on them. On master-detail or tabbed screens, switch across items or tabs (`A → B → C → A`, or `A → B → A` when only two exist) to catch stale panels, duplicated controls and an inactive tab auto-selecting an item that overwrites the active view. On list or async views, test realistic volume (20+ rows) and delayed responses to expose loading waterfalls and layout shifts.
- Locally run only two kinds of case: the cases you write or fix, each red then green, and the downstream cases they affect. Never run the whole suite by hand to prove a change: the CI run of the same commit proves it, cited in the plan's `E2E:` line ([cited CI run](../he/references/plan-checks.md#cited-ci-run)).
- Keep cases isolated and repeatable using existing fixtures and cleanup; hosted runs follow [hosted data](references/hosted-data.md). Do not substitute a mock, direct API mutation or test-only shortcut for the interaction being proved. In a UI journey, never replace a step the person performs in the UI with a direct database or API call (setup fixtures for preconditions, external webhooks that have no UI, and source-of-truth readback stay allowed).
- Assert the visible result and relevant durable effects. For cross-channel journeys, assert every expected in-app message on screen and inspect each external channel's fake or capture (email, SMS, chat, push) to assert what the person actually receives—not only that a job ran or a row recorded it as sent. A completed click, successful request, clean log or zero exit alone is insufficient. Investigate unexpected app/native/network errors and retries that only pass intermittently.
- On failure, preserve the reproduction and useful evidence; distinguish product, fixture, runner and capture defects. With fix authorization, correct the owner, rerun the original case and affected downstream cases, and retain a meaningful regression in the existing suite. Completion requires the corrected journey + affected checks to pass; otherwise report the exact blocker and remaining proof. Retries or weaker assertions do not resolve a defect.
- A user-reported defect reopens the affected journey's verification. Reproduce it, strengthen the assertion or review that missed it, and repeat the fix/retest loop; previous passing evidence cannot close the new report.

## Visual proof and completion

- Capture the smallest useful evidence set. Ordinary regression work needs no video. A change that adds or changes a drag, swipe or animation needs a video of it moving on the deployed test site, for its look review, its PR After and its Testing move; `ship` refuses stills alone. Drive a drag with real pointer steps over realistic data that overflows the screen. When screenshots or video are requested or needed, inspect the delivered media and confirm its subject, required steps and final state. PR evidence form (red ring, video) = [PR text](../he-ship/references/checks.md#pr-text).
- Recorded proof follows the selected route's owner; backend readback + repeatable journey assertions stay here and media checks alone cannot prove acceptance. Captures outside an owned pipeline → existing artifacts + direct inspection; do not invent a compatible report.
- Keep secrets and personal data out of artifacts. Show requested evidence to the user; keep test artifacts local unless the user allows them as repository assets.
- Report tested surfaces, outcomes and exact gaps separately. Assertions, persisted state, deployment identity and visual evidence prove different things. An unavailable device, account, real-service run or unreviewed artifact remains unproven.
