# Send-limit scan and review

Use this reference when a change reaches an unattended send or changes what starts one. [HE-SEND-LIMIT](requirements.md#he-send-limit) sets the send limit.

## What CI scans

The send-limit scan runs in the Semgrep `security` gate during CI checks only. A local `check` skips the send-limit scan.

The scan covers JavaScript and TypeScript `createEmail` calls on an Appwrite `Messaging` client constructed in the same file. The constructor must come from an `appwrite` or `node-appwrite` import or `require` binding. The message ID must be fresh from `ID.unique()`, including a supported alias or a value saved in a local constant. A client passed in from another module or an ID generated another way, such as a random UUID, goes to review.

The scan recognizes these entry points.

- `Deno.cron` callbacks and supported same-file named handlers.
- `addEventListener("scheduled", …)` and `addEventListener("queue", …)` handlers, including their `self.addEventListener` forms.
- Worker default-export object handlers named `scheduled` or `queue`, and async `WorkerEntrypoint` methods with those names.
- A call such as `event.waitUntil(run(event))` in a scheduled or queue method on a Worker export object, when `run` is defined in the same file. This helper match is limited to Worker export objects.

Here, a queue handler means a `queue` listener or Worker handler named `queue`. Other queue consumer APIs go to review.

The scan flags a matching send without a recognized awaited `if` guard. The condition contains an awaited call. The guard returns, throws or continues before the send, or puts the send inside the `if` branch. An awaited call of any purpose can match that syntax. Review must verify that the call reads or enforces a stored send count or checks a stored event ID.

## What review verifies

**Reason for the scope limit.** Whether code runs unattended and which call reaches a person depend on deployment and the provider. For example, an Appwrite function triggered by an `appwrite.json` schedule falls outside the scan.

- Review direct sends outside the supported shape, including `createPush`, `createSms`, other email SDKs, Python sends, scheduled Appwrite functions, webhook handlers, retries and alarms.
- Verify that caller-passed message IDs stay the same for each event across retries. A check against a stored event ID is a valid guard when it prevents a second send for that event.
- Trace other indirect sends and verify a stored cap per period or one send per event.
- Check recorded send-limit debt. CI can pass with a recorded finding subject to [HE-DEBT-SHRINK-ONLY](requirements.md#he-debt-shrink-only). Remove the debt entry when the finding is fixed.
