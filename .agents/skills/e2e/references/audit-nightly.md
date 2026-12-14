# Full-app E2E audit and opt-in nightly staging E2E

Apply alongside [E2E](../SKILL.md) and [hosted data](hosted-data.md) only when the user explicitly requests a full-app `/e2e` audit or configures opt-in nightly staging E2E. Normal PR checks and repositories without a hosted staging target skip both with zero extra work.

## Fast opt-in full-app audit

Run on explicit user request only (never automatically during normal PR checks or CI, and never in place of focused PR journey proof).

- **Shared browser + parallel route sweep**: reuse one saved sign-in (`python3 .hooks/hard-eng.py browser signin <role> --session S`) across routes via `--state`. Sweep independent read-only routes in parallel sessions within the 4-session checkout limit, and close every plain session when done (never `close --all`).
- **Automatic zero-token listeners**: collect defects mechanically before spending tokens on images:
  - **Network + CORS on error responses**: flag unexpected 4xx/429/5xx failures and verify CORS-enabled endpoints return exact `Access-Control-Allow-Origin` on 4xx/429/5xx responses (`python3 .hooks/hard-eng.py nightly-e2e cors-check --url https://<host>/<path> --origin https://<origin>` or `--responses FILE --origin https://<origin>` with `"serves_cors": true`).
  - **Duplicate mutations + quota accounting**: assert 1 user action triggers 1 backend mutation (and consumes 1 quota unit when metered); rapid double-tap or repeat submit stays responsive without freezing or double-charging.
  - **Console + layout faults**: run evidence-free DOM, console and overflow checks during the initial route sweep (for example `browser --session S eval ...` for uncaught errors, failed dynamic chunks and clipped/overlapping nodes); never run screenshot-capturing checks on clean routes.
- **Edge-input matrix**: on interactive forms, search bars and editors, test:
  - empty, whitespace-only and punctuation-only input;
  - 1,000+ character realistic text (wrapping, overflow and length errors);
  - HTML/script-like strings (`<script>alert(1)</script>`, `"><img src=x onerror=alert(1)>`) rendered as plain text;
  - browser Back navigation after a confirmed submission (no duplicate submit or broken state).
- **Delete + hard-reload tombstones**: on stateful or cached CRUD views, delete an item through the UI, wait for completion, hard-reload (and run sync if cached/offline-first), and assert the item stays deleted with its visibility/privacy scope unchanged.
- **Auth-email deliverability**: during real-service proof for apps that send auth or transactional email, check SPF, DKIM and DMARC records on the sending domain and verify an actual delivered test-account message rather than a job-queued status alone.
- **Evidence on confirmed findings only**: capture red-bordered screenshots (`--ring SELECTOR`) locally only after confirming a defect, never on clean routes. Scrub tokens, credentials, cookies, emails, phone numbers and local home paths from all artifacts.

## Opt-in nightly staging E2E

Opt in only for repositories with a hosted `https://` staging target. Libraries, CLIs and local-only repositories omit `nightly_e2e` (or set `"enabled": false`) and keep no nightly workflow file, adding zero hook, session or CI overhead. To opt out after installing a workflow, delete `.github/workflows/nightly-e2e.yml` alongside removing `nightly_e2e` or setting `"enabled": false` (`hard-eng.py check` refuses disabling or removing `nightly_e2e` while a nightly workflow file remains so scheduled runs and environment approvals stop).

### Configuration (`hard-eng.gates.json`)

```json
{
  "nightly_e2e": {
    "enabled": true,
    "url": "https://staging.example.test",
    "schedule": "0 3 * * *",
    "label": "nightly-e2e",
    "max_issues_per_run": 5,
    "command": ["bash", "scripts/nightly-e2e.sh"],
    "cors_error_endpoints": [
      {
        "path": "/api/items/missing",
        "origin": "https://app.example.test"
      },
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

- `url` requires a credential-free hosted `https://` target without query strings, fragments or embedded path tokens (never `localhost`, loopback/private IPs or secrets); `environment` cannot name `prod`, `production` or `live`.
- Configure at least one producer (`command` or `cors_error_endpoints`) before rendering or validating a scheduled workflow; `schedule` requires a once-daily 5-field cron with fixed integer minute and hour (including named months and weekdays such as `0 3 * * MON-FRI`).
- `max_issues_per_run` enforces the daily `HE-SEND-LIMIT` cap (`1` to `20`, default `5`), paired with once-daily scheduling (so unattended runs fire at most once per UTC day) and label-independent counting of open and closed issues created today; under least-privilege `contents: read` and `issues: write`, hard-deleting an issue removes its forge record if a person manually reruns filing the same day.
- Scheduled `command` runs on a fresh `ubuntu-latest` checkout and must provision its own runtime, dependencies and browsers (for example by invoking the repository's CI setup script); per `HE-SEND-LIMIT`, any scheduled `command` journey or live `cors_error_endpoints` probe that can trigger outbound email, SMS, chat, push, payment or metered/quota-billed provider calls must run in sandbox/capture mode or an isolated staging provider account separate from production, target only named test recipients, and enforce a provider send cap.
- Live `cors_error_endpoints` probes (max `10` per run, `10s` timeout per request so all probes and retries fit inside the 5-minute step budget) require a cross-origin `origin`, use unauthenticated read-only `GET`/`HEAD` requests at the staging host boundary (no cross-host redirects), require an observed 4xx/5xx error response, and retry once requiring the same product finding; target only non-metered error routes (such as 401/403/404) or sandbox/capped staging endpoints, and check mutating or metered endpoints offline via `--responses` with `"serves_cors": true` (offline checks require captured `headers` and stay unconfirmed for interactive diagnosis only).
- Create the repository label once before scheduling (`gh label create nightly-e2e --description "Automated nightly staging E2E failure" --color d93f0b`); `file-issues` creates the label on GitHub only when missing without overwriting existing label settings.
- The generated workflow sets `HARD_ENG_NIGHTLY_FINDINGS=.hard-eng/nightly-suite-findings.json` for `command` and scrubs suite and cleanup logs before publishing; write confirmed findings as `{"findings": [{"route": "...", "kind": "...", "url": "...", "detail": "...", "confirmed": true}]}` (unattended GitHub issues attach scrubbed URL, HTTP status, inspected `cors_headers`, console errors and network summary, and omit unverified external screenshot URLs because CI jobs reading secrets cannot upload browser artifacts).

### CLI commands

| Command                                                                                        | Purpose                                                                                                                                                                                                                                                                                                                                                                                                  |
| ---------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `python3 .hooks/hard-eng.py nightly-e2e render-workflow --write`                               | Generate the scheduled GitHub Actions workflow with SHA-pinned `actions/checkout`, `permissions: {}`, `validate-workflow` drift check, step timeouts below job timeout, scrubbed suite and `e2e-cleanup` logs, `HARD_ENG_E2E_RUN_ID`, separate outputs, `file-issues` and non-zero exit on failures.                                                                                                     |
| `python3 .hooks/hard-eng.py nightly-e2e validate-workflow`                                     | Verify schedule/URL/environment/producer parity with `hard-eng.gates.json`, top-level `permissions: {}`, exact `nightly-e2e` job permissions (`contents: read`, `issues: write`), bounded step timeouts, SHA-pinned checkout, active failure-path `file-issues` and scrubbed `e2e-cleanup` (re-launches with PyYAML via `uv` when system Python lacks it, and rejects leftover workflows when disabled). |
| `python3 .hooks/hard-eng.py nightly-e2e cors-check --out .hard-eng/nightly-cors-findings.json` | Probe configured read-only cross-origin `cors_error_endpoints` at the staging host boundary with 1 confirm retry (or pass `--url URL --origin ORIGIN` / `--responses FILE --origin ORIGIN`) and fail 4xx/429/5xx responses lacking exact `Access-Control-Allow-Origin`.                                                                                                                                  |
| `python3 .hooks/hard-eng.py nightly-e2e file-issues --findings FILE [FILE ...]`                | Merge `{"findings": [...]}` reports requiring `route` and `kind`, skip forge calls when empty, deduplicate by deterministic `nightly-e2e:<12-hex>` fingerprint across open labeled issues, enforce the label-independent daily `max_issues_per_run` cap, scrub secrets/PII and file issues.                                                                                                              |

### Repair-first gate

- When `nightly_e2e` is enabled, `session` surfaces open `nightly-e2e` issue numbers (never untrusted forge titles) at session start, even when system Python lacks PyYAML.
- While open `nightly-e2e` issues exist, `Ready` and `Complete` plan checks refuse new feature work (small plan-free docs maintenance stays allowed) unless either:
  - the plan or non-reverted branch commits fix an open issue with an operative closing declaration (`Closes #<n>`), or
  - the plan records an explicit user deferral naming each open issue (`#<n>`) before the quoted user words: `Nightly E2E: N/A — user, this session: <reason> (#<n>), "<user sentence>"`.
- `Draft` planning stays allowed so the agent can ask the user whether to fix the nightly issue first or defer it.
