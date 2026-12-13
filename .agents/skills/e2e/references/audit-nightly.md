# Full-app E2E audit and opt-in nightly staging E2E

Apply alongside [E2E](../SKILL.md) and [hosted data](hosted-data.md) only when the user explicitly requests a full-app `/e2e` audit or configures opt-in nightly staging E2E. Normal PR checks and repositories without a hosted staging target skip both with zero extra work.

## Fast opt-in full-app audit

Run on explicit user request only (never automatically during normal PR checks or CI, and never in place of focused PR journey proof).

- **Shared browser + parallel route sweep**: reuse one saved sign-in (`python3 .hooks/hard-eng.py browser signin <role> --session S`) across routes via `--state`. Sweep independent read-only routes in parallel sessions within the 4-session checkout limit, and close every plain session when done (never `close --all`).
- **Automatic zero-token listeners**: collect defects mechanically before spending tokens on images:
  - **Network + CORS on error responses**: flag unexpected 4xx/429/5xx failures and verify CORS-enabled endpoints return valid `Access-Control-Allow-Origin` on 4xx/429/5xx responses (`python3 .hooks/hard-eng.py nightly-e2e cors-check`).
  - **Duplicate mutations + quota accounting**: assert 1 user action triggers 1 backend mutation (and consumes 1 quota unit when metered); rapid double-tap or repeat submit stays responsive without freezing or double-charging.
  - **Console + layout faults**: flag uncaught page/console errors, failed dynamic chunks, and measured layout defects via `python3 .hooks/hard-eng.py browser measure --session S --name NAME`.
- **Edge-input matrix**: on interactive forms, search bars and editors, test:
  - empty, whitespace-only and punctuation-only input;
  - 1,000+ character realistic text (wrapping, overflow and length errors);
  - HTML/script-like strings (`<script>alert(1)</script>`, `"><img src=x onerror=alert(1)>`) rendered as plain text;
  - browser Back navigation after a confirmed submission (no duplicate submit or broken state).
- **Delete + hard-reload tombstones**: on stateful or cached CRUD views, delete an item through the UI, wait for completion, hard-reload (and run sync if cached/offline-first), and assert the item stays deleted with its visibility/privacy scope unchanged.
- **Auth-email deliverability**: during real-service proof for apps that send auth or transactional email, check SPF, DKIM and DMARC records on the sending domain and verify an actual delivered test-account message rather than a job-queued status alone.
- **Evidence on confirmed findings only**: capture red-bordered screenshots (`--ring SELECTOR`) only for confirmed defects, never for clean routes. Scrub tokens, credentials, cookies, emails, phone numbers and local home paths from all artifacts.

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
    "confirm_retries": 1,
    "command": ["bun", "run", "test:e2e:nightly"],
    "routes": ["/dashboard", "/settings"],
    "cors_error_endpoints": [
      "/api/items/missing",
      {
        "path": "/api/quota",
        "method": "POST",
        "origin": "https://app.example.test",
        "expected_statuses": [429]
      }
    ],
    "workflow": ".github/workflows/nightly-e2e.yml",
    "environment": "staging",
    "repair_first": true
  }
}
```

- `url` requires a credential-free hosted `https://` target (never `localhost`, loopback IPs or embedded secrets).
- `max_issues_per_run` enforces the `HE-SEND-LIMIT` per-run cap (`1` to `20`, default `5`).
- `confirm_retries` defaults to `1` (`0` to `3`): failures that pass on retry are logged as transient blips, and persistent timeout/DNS/runner errors stay separated from product bugs.

### CLI commands

| Command                                                                                   | Purpose                                                                                                                                                                                                                                                                                                                    |
| ----------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `python3 .hooks/hard-eng.py nightly-e2e render-workflow --write`                          | Generate the scheduled GitHub Actions workflow with SHA-pinned `actions/checkout`, `permissions: {}`, `HARD_ENG_E2E_RUN_ID`, `cors-check`, `file-issues` and `if: always()` `e2e-cleanup`.                                                                                                                                 |
| `python3 .hooks/hard-eng.py nightly-e2e validate-workflow`                                | Verify schedule trigger, 40-char checkout pin, top-level permissions and `if: always()` `e2e-cleanup`.                                                                                                                                                                                                                     |
| `python3 .hooks/hard-eng.py nightly-e2e cors-check --out .hard-eng/nightly-findings.json` | Probe configured `cors_error_endpoints` (or pass `--url URL` / `--responses FILE` and `--origin ORIGIN`) and fail 4xx/429/5xx responses missing valid `Access-Control-Allow-Origin`.                                                                                                                                       |
| `python3 .hooks/hard-eng.py nightly-e2e file-issues --findings FILE`                      | Filter `retry_passed: true` / `confirmed: false` transient blips and `infra`/timeout entries, deduplicate confirmed product bugs by deterministic `nightly-e2e:<12-hex>` fingerprint (`route` + `kind`) against open labeled issues, apply `max_issues_per_run`, scrub secrets/PII and file issues (supports `--dry-run`). |
| `python3 .hooks/hard-eng.py nightly-e2e status`                                           | Show enabled/disabled state and open `nightly-e2e` issues.                                                                                                                                                                                                                                                                 |

### Repair-first gate

- When `nightly_e2e` is enabled, `session` surfaces open `nightly-e2e` issues at session start.
- While open `nightly-e2e` issues exist and `repair_first` is `true`, `Ready` and `Complete` plan checks refuse new feature work unless either:
  - the plan or branch commits fix an open issue (`Closes #<n>`), or
  - the plan records an explicit user deferral quoting the user's words: `Nightly E2E: N/A — user, this session: <reason>, "<user sentence>"`.
- `Draft` planning stays allowed so the agent can ask the user whether to fix the nightly issue first or defer it.
