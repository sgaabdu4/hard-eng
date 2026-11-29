# New visual design workflow

Load for a new visual app with no established visual `DESIGN.md`, or an explicit full visual redesign. For routine edits or new screens in an established app, skip this file and use [ux.md](ux.md). Complete Steps 1–3 before `Handoff: Approval`; run Steps 4–5 before calling production UI done.

## 1. Reference Hunter

- Before designing, use [Research](../../research/SKILL.md) + `python3 .hooks/hard-eng.py browser capture <url> --session <name> --name <slug>` to find and screenshot 10 real websites in the niche (or every strong real peer when fewer than 10 live public sites exist; for native mobile/desktop apps, capture real product screenshots or reference galleries).
- Inspect what makes each site work: layout structure, typography, color roles, spacing rhythm, and visual hierarchy.
- Record the admired sites and what each contributed under `## References` in root `DESIGN.md` ([template](../../he/templates/DESIGN.md)), plus candidate design patterns; finalize the chosen direction's tokens and visual system in `DESIGN.md` after the Step 2 pick.
- Save the 3 most admired reference screenshots in `.hard-eng/refs/` (ignored storage) for Steps 2 and 4.

## 2. Three Mockups

- Build 3 distinct visual directions on one local comparison page, each grounded in a different Step 1 reference (never three minor color swaps). For a full redesign of an existing app, this comparison page is a planning-only mockup to choose visual direction; still capture the unmodified app's real Before baseline before edits and verify the real built app for After PR proof ([ux.md](ux.md), `HE-REAL-APP-PREVIEW`).
- Inspect all 3 directions with `python3 .hooks/hard-eng.py browser` on desktop and mobile, and judge each against the Usability rules in [ux.md](ux.md).
- Show the rendered comparison page in the conversation and get the user's pick at `Handoff: Approval` before building production UI (in Autonomous mode, document the chosen direction and why in the plan, per [Participation](../../he/references/workflow.md#participation)).

## 3. AI-Look Ban

Unless the user or brand explicitly asks otherwise, keep the AI-Look Ban starter defaults from [DESIGN.md template](../../he/templates/DESIGN.md) in `## Do's and Don'ts`: no `Inter` font, no purple gradients, no glowing buttons, no serif headline with one italic word, and no four equal stat cards in a row.

If a mockup or page still looks like a generic AI template, discard it and restart from a stronger Step 1 reference.

## 4. Stranger Judge

- Run a fresh-context critique comparing your rendered screenshots against the 3 admired Step 1 references:
  `python3 .hooks/hard-eng.py look <page screenshots> --critique --refs <ref1> <ref2> <ref3>`
- The fresh reviewer scores the design 1–10 against the references, lists every AI-made tell worst first, and names the top 3 changes needed to reach a 9/10.
- Apply those changes and rerun `--critique` until the score reaches at least 9/10 or the user explicitly accepts the result. Keep the normal PR gate (`python3 .hooks/hard-eng.py look <after images>`) separate for shipping.

## 5. Polish Pass

- At web UI build start, follow [ui.md](../../codebase-design/references/ui.md) to build on an established accessible UI kit inside `ui_library` (for example `shadcn/ui`). Tasteful animated details (such as Magic UI) may layer on top only when they follow the web motion and `prefers-reduced-motion` rules in [ux.md](ux.md) (`Design system`).
- Inspect every page at the standard capture widths (`390px`, `768px`, `1280px` via `browser capture`) plus an explicit `375px` narrow-phone check (`python3 .hooks/hard-eng.py browser --session <name> set viewport 375 900`, then screenshot/measure) to catch tight phone overflow.
- Fix spacing, alignment, overflow, and `:hover`, `:focus-visible`, and `:active` states before calling the UI done.
