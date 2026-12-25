# Calls to a model or another paid service

Code decides first. A model gets only what code cannot settle, and the plan says why.

Before the call:
- Settle every clear case in code, and count each skipped call with its reason.
- Check consent, safety, opt-out and whether the item still needs an answer. Do this in code, never only in the prompt.
- Store a claim for this one try, so that a second worker, a repeated webhook or a retry does not pay twice.
- Stop at the limit for one person or item and at the day and month limits of the owner. These limits are stored data that the owner can edit. At a limit, use the plain way or hand over to a person.

The call:
- Send the least input that still works. The history has a fixed size, however long the talk gets. Pictures are made smaller.
- Fixed instructions come first and changing facts last, so that the provider can reuse the start. Check in a real run that it was reused.
- Take the cheapest model and the lowest effort that pass the eval.
- Ask for a typed answer with a schema.
- Turn off the retries of the client library when your code counts tries.

After the call:
- Check the answer in code: only allowed options, no invented price or fact, the required sentences are there. If it fails, use the plain way.
- Look again whether the answer is still wanted: a person took over, a newer message came, the item was cancelled.
- Store model, tokens, cost and result for each call, also for a failed one. Keep no personal text in the log.

Proof: an eval with real samples, cleaned of personal data, recorded with `hard-eng eval --feature <name>`, whose answers must hold when the model, the prompt or the effort changes. For each case that code decides, test the near ones too: a "no", a correction, two matches at once. An answered unknown becomes a rule or a stored fact, so that the next one costs nothing.
