# AI and paid-media calls

Apply to any product code calling an LLM or paid media API (vision, OCR, audio transcription, chat, classification, extraction). Treat the model as last resort and apply [HE-SEND-LIMIT](requirements.md#he-send-limit) and [HE-REAL-SERVICE-RUN](requirements.md#he-real-service-run).

## Plan + boundaries

- **Deterministic first**: state in the plan's `AI calls:` line why code cannot decide, list the deterministic path that runs first, and require a structured output schema.
- **Skip rule**: never call a model or paid media API when a deterministic check already settles the item; record each skip with its reason so a person can see why.
- **Pre-model code checks**: run safety, crisis, opt-out and business eligibility checks in code *before* the model, never only in prompt wording.
- **Revalidate output in code**: pass only eligible options to the model and validate its structured output in code; the model cannot override eligibility, invent prices or facts, or bypass constraints. Enforce required client-facing rules (disclosures, blocked claims) with a deterministic post-check and safe fallback, not prompt instructions alone.
- **Recheck just before the call**: skip and record the reason when the item is no longer current (replaced, already decided by a person, cancelled) or the input cannot be read.
- **Takeover + queued replies**: in user-facing or stateful flows, stop automation immediately on human reply, opt-out or eligibility change; recheck live state and turn freshness right before sending queued replies or follow-ups.

## Spend, retries + owner controls

- **Claim before calling**: claim each item or turn durably before a paid model or media call so replays and retries never pay twice.
- **No stacked retries**: when code counts its own tries (retry loop, job attempts or retry wrapper), turn off the SDK's built-in retries (`max_retries=0` in Python, `maxRetries: 0` in JS/TS); otherwise a timed-out call can pay more than once. Hard Eng's full check flags OpenAI and Anthropic SDK clients constructed with retries left on alongside in-file retry wrappers or loops; cross-file or queue-backed try counters are enforced in review.
- **Caps + fallback**: enforce a hard per-entity or per-conversation call cap and a period budget, falling back deterministically or to a person with a plain reason when reached.
- **Owner-set spend limits**: store daily and monthly spend limits in the billing currency in the database, editable from the admin screen—never fixed in code. Provide an explicit `Unlimited` option stored as no limit (`null`/absent, never a large sentinel number); the default may be `Unlimited` when the owner chooses it. Under `Unlimited`, skip nothing for budget, but still record and display spend.
- **Live spend view**: show admin spend today and this month against each limit, remaining money, items checked, average cost per item, and skipped calls grouped by reason. Show a warning at 80% of a set limit; when reached, route items to a person with a plain reason.
- **Cost from provider usage**: record every call's model, input, output, cache-read and cache-write tokens, cost and outcome (answer, error, or skipped with reason). Read tokens from the provider's usage response, including calls that fail after usage returns. Compute cost from a per-model price table in code using integer whole minor units (no floats).
- **Audited access**: enforce staff-only access on the server for reading spend or changing limits; log every limit change with actor, old value and new value.
- **Manual rerun**: a staff rerun control routes the item through the normal try counter and spend limits; it never calls the model directly or resets spend.

## Caching, inputs + privacy

- **Prompt caching**: place useful fixed instructions and shared facts before the cache breakpoint and keep timestamps, user state and dynamic lookups strictly after it. Cache only when the fixed prefix meets the model's minimum cacheable length; never pad to reach the minimum—skip caching and record the measured reason instead. Confirm cache reads > 0 in a real multi-call run.
- **Minimal O(1) inputs**: choose the cheapest model and lowest effort that hold quality on real samples; bound rolling history plus compact state to O(1) per turn; send the smallest input preserving answers (for example downscaled images); gate paid media calls to eligible items with size caps, retry on pending media, and clean handoff if unreadable.
- **Scrubbed logs + learning loop**: log unknown facts and handoffs as scrubbed, non-identifying categories (never raw personal text); feed resolved answers back into deterministic rules or cached shared facts to shrink future spend. Clear stored AI profile or state snapshots inside the product's account-deletion cascade.

## Proof

- Keep a small eval of real samples whose answers must hold when the model, effort, prompt or input size changes; record token counts and cache-read proof in the plan ([HE-REAL-SERVICE-RUN](requirements.md#he-real-service-run)).
- Add adversarial tests for every deterministic shortcut replacing an AI call (negations, refusals, corrections, multi-match ambiguity); ask a short clarifying question or fall back on ambiguity rather than guessing.
