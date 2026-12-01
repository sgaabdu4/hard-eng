# Deno 2 Edge Functions

Supabase Edge Functions run on Deno 2. Hard Eng automatically discovers `supabase/functions/deno.json` or `deno.jsonc` (or per-function `deno.json`/`deno.jsonc`, whenever there is no co-located `package.json`) as a `deno` package group — zero Deno tooling is installed in non-Deno repos.

## Workspace layout

Use one Deno 2 workspace at `supabase/functions/deno.json` so all functions share one `deno.lock`, one `_shared/` directory, and one test/coverage run:

```text
supabase/functions/
  deno.json          # "workspace": ["./stripe-webhook", "./create-checkout"]
  deno.lock          # committed; verified by `deno install --frozen`
  _shared/
    db.ts
    validation.ts
  stripe-webhook/
    deno.json        # member imports/config
    index.ts         # pure handler exported for unit tests + Deno.serve entrypoint
    index_test.ts
```

- Declare external dependencies in `deno.json` `"imports"` with exact pinned `jsr:` or `npm:` versions (avoid unpinned `esm.sh` URLs), and commit `deno.lock` (`deno install` in `supabase/functions/` before running Hard Eng setup/update on an existing scaffold).
- Legacy `supabase/functions/import_map.json` layouts without `deno.json` do not trigger Hard Eng Deno gates; migrate to a workspace `supabase/functions/deno.json` (required whenever `_shared/` exists alongside per-function manifests).
- Separate the HTTP handler (`export async function handleRequest(req: Request, deps: Deps): Promise<Response>`) from `if (import.meta.main) { Deno.serve((req) => handleRequest(req, liveDeps())); }` so tests exercise real request/response handling without booting sockets.
- Keep `compilerOptions.types` on the workspace root `deno.json` only (pointing to `.hooks/untrusted-input.d.ts`, for example `["../../.hooks/untrusted-input.d.ts"]`); Deno 2 workspace members inherit root `compilerOptions`. Rerunning Hard Eng setup writes this automatically for JSON `deno.json`; add it manually for `deno.jsonc` with comments or trailing commas.
- Declare that types file for each function, or the function fails to start with `Module not found ".../.hooks/untrusted-input.d.ts"`: `supabase functions serve` gives a function only `supabase/functions` and its declared files. In `supabase/config.toml`, set `static_files = ["../.hooks/untrusted-input.d.ts"]` under each `[functions.<name>]`; in `supabase/config.jsonc`, set `"static_files": ["../.hooks/untrusted-input.d.ts"]` in each entry of `"functions"`. The path is relative to `supabase/`.
- List every import that a function uses in that function's own `deno.json`, also when the workspace root lists it: a deploy takes the function's own manifest as its import map and does not apply the root's `imports`.

## Strict validation and authentication

- Every `await req.json()` and `JSON.parse(...)` returns `unknown` (`HE-UNTRUSTED-JSON`); parse with a schema validator (`zod` or the project's existing validator) or a type guard at the boundary before reading fields. Never use `as T` casts (except `as const`) or `any`.
- **Authenticated user endpoints**: extract the bearer token from `req.headers.get("Authorization")`, verify it explicitly via `auth.getClaims(token)` or `auth.getUser(token)` (see [rls-and-auth](rls-and-auth.md#api-keys-and-server-auth-verification); set `verify_jwt = false` in `supabase/config.toml` / `config.jsonc` when using asymmetric signing keys), and construct a **per-request** user-scoped client forwarding `Authorization` so RLS stays enforced. Never share a user-scoped client across requests.
- **Public webhooks (Stripe, Resend, GitHub, etc.)**: set `verify_jwt = false` for that specific function in `supabase/config.toml` / `config.jsonc`, and verify the cryptographic signature on the **raw request body** (`await req.text()`):
  - Stripe in Deno: always use async `await stripe.webhooks.constructEventAsync(body, sig, secret)` (Node's sync `constructEvent` fails on SubtleCrypto in Deno).
  - Generic HMAC webhooks: verify with Web Crypto `crypto.subtle.verify` (constant-time); when the provider signs a timestamp header (for example Svix/Resend or Slack), reject missing or stale timestamps and deduplicate on the signed event ID. When the provider signs only the raw request body and not headers (for example GitHub, where `X-Hub-Signature-256` does not cover `X-GitHub-Delivery`), never rely on an unsigned delivery header alone for replay protection: derive the unique idempotency key from signed payload data (such as `SHA-256(rawBody)` or a signed event/resource/timestamp tuple) and enforce idempotent state transitions inside the transaction.
  - Make webhook processing idempotent without dropping failed retries: perform the unique `external_id` insert (`ON CONFLICT DO NOTHING`) and state mutation inside one atomic Postgres transaction (via an RPC) so a failed run rolls back and lets the provider retry cleanly; for external side effects (emails, payouts, downstream APIs — `HE-SEND-LIMIT`), claim the event in a durable outbox/status row (`pending` -> `sent`/`failed` with a unique key) and dispatch via a retryable worker or mark completed only after the idempotency-keyed call succeeds.

## Performance, limits, and Hard Eng gates

- Hoist constant regexes (`HE-HOT-PATH` `regex-built-in-function-javascript` fails regex construction inside functions), compiled validators, and stateless helpers to module scope.
- Avoid barrel re-exports and heavy Node polyfills; large bundles slow cold starts and burn startup memory.
- Respect Edge Function runtime caps (wall-clock, CPU time, and memory per plan): offload long-running or multi-step batch work to durable queues/cron rather than holding open HTTP requests.
- Hard Eng's Deno template ([gates.md](../../he/references/gates.md)) enforces `lockfiles`, `format`, `lint`, `types`, `typing-style` (`HE-UNTRUSTED-JSON` blocks `as T` and JSDoc type assertions), `tests` (`HE-COVERAGE-MIN` >= 70% lines), `duplicates`, `vulnerabilities` (note: `deno audit` audits npm dependencies in `deno.lock`; Deno 2 does not yet publish a separate advisory feed for JSR-only packages), `freshness` (adding `-r` only for Deno workspaces), `security`, and `performance` (`HE-PERFORMANCE-SUITE`, or a reviewed `performance_exception`). CI installs `deno@latest`, while Supabase's hosted Edge Runtime pins its own Deno release; verify function deploys against staging (`HE-REAL-SERVICE-RUN`) so newer Deno APIs do not break at runtime.
- Keep `.semgrepignore` comment-only (any non-comment entry fails `HE-NO-SWITCH-OFF`). Never suppress Deno checks (`deno-lint-ignore`, `deno-fmt-ignore`, `deno-coverage-ignore*`, `Deno.test.ignore`, `Deno.test.only`, `it.ignore`, `ignore: true`, `lint.rules.exclude`, `compilerOptions.strict: false`, or `compilerOptions.noCheck: true` all fail `HE-NO-SWITCH-OFF`).
