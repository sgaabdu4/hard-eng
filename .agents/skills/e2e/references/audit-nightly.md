# Full-app E2E audit and opt-in nightly staging E2E

Apply alongside [E2E](../SKILL.md) and [hosted data](hosted-data.md) only when the user explicitly requests a full-app `/e2e` audit or configures opt-in nightly staging E2E. Normal PR checks and repositories without a hosted staging target skip both with zero extra work.

## Fast opt-in full-app audit

Run on explicit user request only (never automatically during normal PR checks or CI, and never in place of focused PR journey proof).

- **Shared browser + parallel route sweep**: reuse one saved sign-in (`python3 .hooks/hard-eng.py browser signin <role> --session S`) across routes via `--state`. Sweep independent read-only routes in parallel sessions within the 4-session checkout limit, and close every plain session when done (never `close --all`).
- **Automatic zero-token listeners**: collect defects mechanically before spending tokens on images:
  - **Network + CORS on error responses**: flag unexpected 4xx/429/5xx failures and verify CORS-enabled endpoints return exact `Access-Control-Allow-Origin` on 4xx/429/5xx responses (`python3 .hooks/hard-eng.py nightly-e2e cors-check --url https://<host>/<path>` or `--responses FILE --origin https://<origin>`).
  - **Duplicate mutations + quota accounting**: assert 1 user action triggers 1 backend mutation (and consumes 1 quota unit when metered); rapid double-tap or repeat submit stays responsive without freezing or double-charging.
  - **Console + layout faults**: run evidence-free DOM, console and overflow checks during the initial route sweep (for example `browser --session S eval ...` for uncaught errors, failed dynamic chunks and clipped/overlapping nodes); never run screenshot-capturing checks on clean routes.
- **Edge-input matrix**: on interactive forms, search bars and editors, test:
  - empty, whitespace-only and punctuation-only input;
  - 1,000+ character realistic text (wrapping, overflow and length errors);
  - HTML/script-like strings (`<script>alert(1)</script>`, `"><img src=x onerror=alert(1)>`) rendered as plain text;
  - browser Back navigation after a confirmed submission (no duplicate submit or broken state).
- **Delete + hard-reload tombstones**: on stateful or cached CRUD views, delete an item through the UI, wait for completion, hard-reload (and run sync if cached/offline-first), and assert the item stays deleted with its visibility/privacy scope unchanged.
- **Auth-email deliverability**: during real-service proof for apps that send auth or transactional email, check SPF, DKIM and DMARC records on the sending domain and verify an actual delivered test-account message rather than a job-queued status alone.
- **Evidence on confirmed findings only**: capture red-bordered screenshots (`--ring SELECTOR`) only after confirming a defect, never on clean routes. Scrub tokens, credentials, cookies, emails, phone numbers and local home paths from all artifacts.

## Opt-in nightly staging E2E

Opt in only for repositories with a hosted `https://` staging target. Libraries, CLIs and local-only repositories omit `nightly_e2e` (or set `"enabled": false`), adding zero hook, session or CI overhead.

### Configuration (`hard-eng.gates.json`)

```json
{
  "nightly_e2e": {
    "enabled": true,
    "url": "https://staging.example.test",
    "schedule": "0 3 * * *",
    "label": "nightly-e2e",
    "max_issues_per_run": 5,
    "command": ["bun", "run", "test:e2e:nightly"],
    "cors_error_endpoints": [
      "/api/items/missing",
      {
        "path": "/api/items/denied",
        "method": "GET",
        "origin": "https://app.example.test",
        "expected_statuses": [401, 403]
      }
    ],
    "workflow": ".github/workflows/nightly-e2e.yml",
    "environment": "staging"
  }
}
```

- `url` requires a credential-free hosted `https://` target without query strings or fragments (never `localhost`, loopback/private IPs or embedded secrets).
- `max_issues_per_run` enforces the daily `HE-SEND-LIMIT` cap (`1` to `20`, default `5`), counted across reruns using forge issue creation timestamps.
- Live `cors_error_endpoints` probes are restricted to read-only `GET`/`HEAD` requests and retry once to separate transient blips and infrastructure faults from confirmed product bugs; check mutating error endpoints offline via `--responses` from tagged sandbox E2E runs.
- Create the repository label once before scheduling (`gh label create nightly-e2e --description "Automated nightly staging E2E failure" --color d93f0b`); `file-issues` also ensures the label exists on GitHub before creating issues.
- The generated workflow sets `HARD_ENG_NIGHTLY_FINDINGS=.hard-eng/nightly-suite-findings.json` for `command`; write confirmed findings there as `{"findings": [{"route": "...", "kind": "...", "url": "...", "detail": "...", "confirmed": true}]}` (optional `screenshot` must be a scrubbed `https://` URL, never a runner-local path).

### CLI commands

| Command                                                                                        | Purpose                                                                                                                                                                                                                                                                            |
| ---------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `python3 .hooks/hard-eng.py nightly-e2e render-workflow --write`                               | Generate the scheduled GitHub Actions workflow checking `enabled`, SHA-pinned `actions/checkout`, `permissions: {}`, `HARD_ENG_E2E_RUN_ID`, separate CORS/suite outputs, `file-issues`, `e2e-cleanup` and non-zero exit on failures.                                               |
| `python3 .hooks/hard-eng.py nightly-e2e validate-workflow`                                     | Verify schedule trigger, top-level `permissions: {}`, restricted nightly job permissions, SHA-pinned checkout, active `always()` `file-issues` and `e2e-cleanup` in the same job.                                                                                                  |
| `python3 .hooks/hard-eng.py nightly-e2e cors-check --out .hard-eng/nightly-cors-findings.json` | Probe configured read-only `cors_error_endpoints` with 1 confirm retry (or pass `--url URL` / `--responses FILE --origin ORIGIN`) and fail 4xx/429/5xx responses lacking exact `Access-Control-Allow-Origin`.                                                                      |
| `python3 .hooks/hard-eng.py nightly-e2e file-issues --findings FILE [FILE ...]`                | Merge `{"findings": [...]}` reports, keep only confirmed non-infra product bugs, deduplicate by deterministic `nightly-e2e:<12-hex>` fingerprint (`route` + `kind`) across all open labeled issues, enforce the daily `max_issues_per_run` cap, scrub secrets/PII and file issues. |

### Repair-first gate

- When `nightly_e2e` is enabled, `session` surfaces open `nightly-e2e` issue numbers (never untrusted forge titles) at session start, even when system Python lacks PyYAML.
- While open `nightly-e2e` issues exist, `Ready` and `Complete` plan checks refuse new feature work unless either:
  - the plan or non-reverted branch commits fix an open issue (`Closes #<n>`), or
  - the plan records an explicit user deferral naming each open issue (`#<n>`) and quoting the user's words: `Nightly E2E: N/A — user, this session: <reason> (#<n>), "<user sentence>"`.
- `Draft` planning stays allowed so the agent can ask the user whether to fix the nightly issue first or defer it.
