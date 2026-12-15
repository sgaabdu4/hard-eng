# Promote HE-SEND-LIMIT to a check

Type: research
Status: answered
Assignee: research builder
Blocked by: none

## Question

The draft rule of slice 13 matches a known send call (email, SMS, push or chat SDK) inside code that a scheduler or queue starts, with no read of a stored count in the same handler. Run on sealed copies of the installed projects, how many findings are true and how many are false, for each pattern? A pattern with false findings is declined, and the count is recorded here; sends behind helpers stay guidance.

## Coordinator answer (14 Dec 2026)

Build a static check for the patterns a scan can see (slice 13). Open research: run the draft rule on real installed copies and count true and false findings; decline a pattern only with that count.

## Answer (14 Dec 2026)

Method: the default-branch tree of every installed repository on this Mac, 26 trees in all. Local clones that share one tree count once. Each tree was a `git archive` copy. Nothing ran in the copies except Semgrep 1.187.0 from the uv cache, with `--offline`, `--metrics=off` and `--disable-version-check`, and with test files excluded. I wrote each rule in the draft below first against one matching and one non-matching sample outside the copies. Every scan error was a parse error or a timeout, and I checked each timed-out file: none holds a scheduler form or a send. So the errors hide no hit.

### What starts unattended code in the copies

- `Deno.cron`: no use. A Workers `scheduled` handler: 1, with no send. A `queue` handler: none.
- Appwrite config `schedule`: 12 entries. Half of them name code outside their own repository, or a path that does not exist. A check of one repository cannot reach that code. Another repository sets its schedule in a deploy script, and its config holds no schedule.
- Supabase: 3 `pg_cron` jobs in 1 repository. 2 wake an edge function through a URL kept in a vault secret, and 1 runs SQL only. No copy's Supabase config held a schedule. So no static scan of these copies can link a cron job to the function it wakes.
- In all, the config link reaches only 6 of the 12 Appwrite schedules and none of the Supabase jobs.

### Sends in that code, listed by hand

- 9 direct SDK send calls: 8 Appwrite messaging calls and 1 billed LLM SDK call. Of the 8 Appwrite calls, 4 are rule hits, 3 pass a message ID from the caller, and 1 sits in a function that holds a dedupe flag.
- Many more sends sit behind helpers: an injected email sender, and chat-provider and email calls whose URL is a constant. These are in 2 repositories. No draft rule sees them, as the question expected, so they stay guidance.

### Findings per pattern

I joined the targets for the config rules by hand. This also covered the cross-repository and deploy-script cases, so that each hit could be judged.

| Pattern | Hits | True | False | Result |
|---|---|---|---|---|
| Scheduler in code (`Deno.cron`, `addEventListener` `scheduled`/`queue`, Workers `scheduled`/`queue`) with any send | 0 | 0 | 0 | not measured: no use with a send |
| Push: Appwrite `createPush` with `ID.unique()` | 3 | 0 | 3 | declined |
| Email: Appwrite `createEmail` with `ID.unique()` | 1 | 1 | 0 | 1 true, found only through the cross-repository join |
| SMS: `$X.messages.create` (Twilio shape) | 1 | 0 | 1 | declined |
| SMS: Appwrite `createSms`; email SDKs (`emails.send`, `sendMail`, `SendEmailCommand`); other push SDKs; chat (`chat.postMessage`, chat and webhook hosts); all Python forms | 0 | 0 | 0 | not measured |

Why each false hit is false:
- Push: the caller sends only for the rows that it created in this run, and it stores those rows before the push. So the limit is in the caller.
- Push: the caller stores a last-sent state in the same row write, before the push. So the limit is in the caller.
- Push: only person-started commands reach the send. I traced every caller chain five levels up: each one ends in a command dispatcher. The one scheduled call into that dispatcher uses a command that does not reach the push. The same function also runs on a schedule, and a folder scope cannot tell which entry reaches a send.
- SMS: the match is an LLM SDK call that shares the method name `messages.create`, so the pattern is wrong for SMS. A billed call counts as a send under HE-SEND-LIMIT. The hit is still false, because the job keeps a stored attempt cap.

The true hit: an error alarm email is sent with a new ID on each fatal run and after each failed login. Its callers keep only an in-memory error counter and no stored last-alert state. HE-SEND-LIMIT names this case.

The rules skipped 4 Appwrite sends: 3 that take their message ID from the caller, and 1 in a function that holds a dedupe flag. These are skipped, not judged. A wrapper only passes the ID on, and a caller could still pass a new ID on each run.

### Conclusion for slice 13

- The CI security scan checks direct Appwrite email with fresh message IDs in recognized scheduled and queue handlers and same-file helpers passed to `waitUntil`. The scheduler-in-code draft found 0 true and 0 false findings in 26 installed trees. Seeded cases prove detection. Real-tree detection remains unmeasured.
- Appwrite push had 0 true and 3 false findings. Generic `messages.create` had 0 true and 1 false. Other SDK shapes had 0 true and 0 false. Those forms stay review-only.
- Config-linked email had 1 true and 0 false findings through a cross-repository join. The config link reaches half of the Appwrite schedules and no Supabase job. Other indirect sends appeared in two installed projects without a draft finding. Review covers these cases, production schedules and provider billing.

Draft rules, as run:

```yaml
rules:
  - id: send-limit-code-scheduled-js
    languages: [typescript, javascript]
    severity: WARNING
    message: A handler that a scheduler or queue starts sends with no stored count or event ID in it (HE-SEND-LIMIT)
    patterns:
      - pattern-either:
          - patterns:
              - pattern-either:
                  - pattern-inside: Deno.cron($NAME, $SCHED, $HANDLER)
                  - pattern-inside: Deno.cron($NAME, $SCHED, $OPTS, $HANDLER)
                  - pattern-inside: addEventListener("scheduled", $HANDLER)
                  - pattern-inside: addEventListener("queue", $HANDLER)
              - metavariable-regex:
                  metavariable: $HANDLER
                  regex: ^(?![\s\S]*(?i:(sent|send|notified|reminded|message)_?(count|total|today|at|log|ledger|key)|daily_?(limit|cap|count)|max_?sends|quota|rate_?limit|idempoten|dedup))
          - patterns:
              - pattern-inside: |
                  {..., $METHOD($...P) { $...BODY }, ...}
              - metavariable-regex:
                  metavariable: $METHOD
                  regex: ^(scheduled|queue)$
              - metavariable-regex:
                  metavariable: $...BODY
                  regex: ^(?![\s\S]*(?i:(sent|send|notified|reminded|message)_?(count|total|today|at|log|ledger|key)|daily_?(limit|cap|count)|max_?sends|quota|rate_?limit|idempoten|dedup))
      - pattern-either: &js-sends
          - pattern: '$X.createPush(ID.unique(), ...)'
          - pattern: '$X.createEmail(ID.unique(), ...)'
          - pattern: '$X.createSms(ID.unique(), ...)'
          - pattern: '$X.createPush({..., messageId: ID.unique(), ...})'
          - pattern: '$X.createEmail({..., messageId: ID.unique(), ...})'
          - pattern: '$X.createSms({..., messageId: ID.unique(), ...})'
          - pattern: $X.emails.send(...)
          - pattern: $X.sendMail(...)
          - pattern: $X.messages.create(...)
          - pattern: $X.chat.postMessage(...)
          - pattern: $X.sendEachForMulticast(...)
          - pattern: $X.sendMulticast(...)
          - pattern: $X.sendNotification(...)
          - pattern: $X.sendPushNotificationsAsync(...)
          - pattern: new SendEmailCommand(...)
          - pattern: fetch("=~/^https://(hooks\.slack\.com|discord(app)?\.com/api/webhooks|api\.telegram\.org|graph\.facebook\.com|fcm\.googleapis\.com|exp\.host|onesignal\.com|api\.resend\.com|api\.sendgrid\.com|api\.postmarkapp\.com|api\.mailgun\.net|api\.twilio\.com)/", ...)
  - id: send-limit-config-scheduled-js
    languages: [typescript, javascript]
    severity: WARNING
    message: A function that the Appwrite or Supabase schedule starts sends with no stored count or event ID in the same function (HE-SEND-LIMIT)
    patterns:
      - pattern-either:
          - pattern-inside: |
              function $F($...P) { $...BODY }
          - pattern-inside: |
              async function $F($...P) { $...BODY }
          - pattern-inside: |
              ($...P) => { $...BODY }
          - pattern-inside: |
              async ($...P) => { $...BODY }
          - pattern-inside: |
              {..., $M($...P) { $...BODY }, ...}
          - pattern-inside: |
              class $C { ... $M($...P) { $...BODY } ... }
      - metavariable-regex:
          metavariable: $...BODY
          regex: ^(?![\s\S]*(?i:(sent|send|notified|reminded|message)_?(count|total|today|at|log|ledger|key)|daily_?(limit|cap|count)|max_?sends|quota|rate_?limit|idempoten|dedup))
      - pattern-either: *js-sends
  - id: send-limit-config-scheduled-dart
    languages: [dart]
    severity: WARNING
    message: A function that the Appwrite schedule starts sends with no stored count or event ID in the same function (HE-SEND-LIMIT)
    patterns:
      - pattern-either:
          - pattern: |
              $RET $F(...) async { ... <... $X.createPush(..., messageId: ID.unique(), ...) ...>; ... }
          - pattern: |
              $RET $F(...) async { ... <... $X.createEmail(..., messageId: ID.unique(), ...) ...>; ... }
          - pattern: |
              $RET $F(...) async { ... <... $X.createSms(..., messageId: ID.unique(), ...) ...>; ... }
          - pattern: |
              $RET $F(...) async { ... <... "=~/^https://(hooks\.slack\.com|discord(app)?\.com/api/webhooks|api\.telegram\.org|graph\.facebook\.com|fcm\.googleapis\.com|api\.resend\.com|api\.sendgrid\.com|api\.twilio\.com)/" ...>; ... }
      - pattern-not-regex: (?i)(sent|send|notified|reminded|message)_?(count|total|today|at|log|ledger|key)|daily_?(limit|cap|count)|max_?sends|quota|rate_?limit|idempoten|dedup
  - id: send-limit-config-scheduled-python
    languages: [python]
    severity: WARNING
    message: A function that the Appwrite schedule starts sends with no stored count or event ID in the same function (HE-SEND-LIMIT)
    patterns:
      - pattern-either:
          - pattern: |
              def $F(...):
                ...
                <... $X.create_push(..., message_id=ID.unique(), ...) ...>
                ...
          - pattern: |
              def $F(...):
                ...
                <... $X.create_email(..., message_id=ID.unique(), ...) ...>
                ...
          - pattern: |
              def $F(...):
                ...
                <... $X.create_sms(..., message_id=ID.unique(), ...) ...>
                ...
          - pattern: |
              def $F(...):
                ...
                <... $X.messages.create(...) ...>
                ...
          - pattern: |
              def $F(...):
                ...
                <... $X.send_message(...) ...>
                ...
          - pattern: |
              def $F(...):
                ...
                <... $X.sendmail(...) ...>
                ...
          - pattern: |
              def $F(...):
                ...
                <... $X.chat_postMessage(...) ...>
                ...
          - pattern: |
              def $F(...):
                ...
                <... requests.post("=~/^https://(hooks\.slack\.com|discord(app)?\.com/api/webhooks|api\.telegram\.org|graph\.facebook\.com|fcm\.googleapis\.com|api\.resend\.com|api\.sendgrid\.com|api\.twilio\.com)/", ...) ...>
                ...
      - pattern-not-regex: (?i)(sent|send|notified|reminded|message)_?(count|total|today|at|log|ledger|key)|daily_?(limit|cap|count)|max_?sends|quota|rate_?limit|idempoten|dedup
```
