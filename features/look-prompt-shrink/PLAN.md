# A big closing look fits the agy input limit

Status: Draft

## Outcome + scope

A closing `look` of 63 images with a design document and earlier findings reaches agy whole, under the input limit that `models.INPUT_BYTES` owns, and agy writes every Recheck line. Non-goals: the input limit guard itself (the hotfix plan `features/look-prompt-limit/PLAN.md`); other reviewers.
Journeys: N/A — no product user journey; this is an agent tool command.

## Sources + coverage

Sources: hard-eng issue #937, read in full; the hotfix plan `features/look-prompt-limit/PLAN.md` and its model run table, read in full
Reviewer: N/A — pending; a second reader runs before this plan goes Ready.
Deliverables: None

- #937 a 63-image closing look on agy writes every Recheck line: Open — which shrink gives a fit for real measure records (Blockers)

## Repository context

Owners: `.hooks/look_facts.py` (`measured_text`, the measured block of each image); `.hooks/look.py` (`prompt_for`, `MEASURED_SECTION`); `.hooks/models.py` (`INPUT_BYTES`, `too_long`).
Same cause: N/A — the guard of the hotfix covers each place that sends a long prompt (look, dispute and critique through `look_reviewer.run_reviewer`, and challenge); `release_canary.py` sends agy one short fixed task.
Single source: The limit stays in `models.INPUT_BYTES`; the shrink reads it and keeps no copy.

## Decisions + authorization

Blockers: Which shrink to build. Facts from the hotfix: the 208,544-byte fixture prompt held 196,012 bytes of measured values; each image block repeats about 1,023 bytes of the same kind sentences; with every kind filled a block is 6,081 to 12,339 bytes, so 63 images give 383,103 to 777,357 bytes, and a legend that states the sentences once saves only about 64,000. Code decides every measured item from the values, so the answer needs the keys of each kind, not the passing rows. agy reads a file in the work folder whole, at most 46,080 bytes per read call (8 calls for 297,255 bytes). Options in the order the task owner set: fewer rows and keys per image; the measured values in a file in the image folder; image batches.
Handoff: Clarification
Authority: Autonomous — "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11)

## Acceptance + steps

- [ ] A 63-image closing look with a 12,000-byte design document and 9 earlier findings builds a prompt under `models.INPUT_BYTES["agy"]` → test to name when the shrink is chosen
- [ ] A real agy run on that fixture writes all 9 Recheck lines and is not "skipped Recheck" → real run, recorded under Verification

## Baseline + execution

Result: Pending
Evidence: Pending — the base is the hotfix branch after it merges.
Execution: one builder after the hotfix merges; each code-defect review runs through `challenge`.

## Risks + recovery

A shrink changes the measured text, and `look_records.image_keys` hashes it, so each carried look record runs once more after the release. Recovery: revert the commits.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Pending
Evidence: Pending
E2E: N/A — agent tool command with no user journey.
Real service: Required — agy: one closing look on the fixture after the shrink.
AI calls: N/A — the change adds no AI call.
Retro: Pending
