# Send-limit scan and review

Use this reference when a change reaches an unattended send or changes what starts one. [HE-SEND-LIMIT](requirements.md#he-send-limit) sets the send limit.

## What CI scans

The send-limit scan runs in the Semgrep `security` gate during CI checks only. A local `check` skips the send-limit scan.

The scan covers JavaScript and TypeScript `createEmail` calls on an Appwrite `Messaging` client constructed in the same file, either in a `const` binding or inline at the send. It recognizes bare, `npm:` and URL specifiers ending in `appwrite` or `node-appwrite`, with an optional `@version`. The scan matches these bindings.

- Named imports `Messaging` and `ID`, with either or both renamed using `as`.
- A namespace import `import * as sdk` or a `const sdk = require(...)` binding, using `sdk.Messaging` and `sdk.ID`.
- A destructured `const` from `require(...)` with `Messaging` and either `ID` or `ID: MessageID`, in either order.

The message ID must come from `ID.unique()` or the corresponding binding above. The scan matches that expression or a `const` initialized with it, passed as the first argument or as the `messageId` property, including `{ messageId }` shorthand. The scan stays silent when the `Messaging` client comes from another module or the message ID is made another way, such as with a random UUID. Review those sends.

A queue handler runs once per message from a message queue. For queue handlers, the scan looks for a `"queue"` listener or a Worker handler named `queue`. The scan stays silent on other queue consumer APIs. Review their sends.

The scan recognizes these entry points.

- `Deno.cron(name, schedule, handler)` and `Deno.cron(name, schedule, options, handler)`.
- `addEventListener("scheduled", handler)` and `addEventListener("queue", handler)`, including `self.addEventListener` with either event.
- For those cron and listener registrations, the callback can be an inline block arrow or function expression. A named callback must be passed by name and declared as `function run(...) { ... }` or `async function run(...) { ... }` in the same file, before or after the registration.
- Worker `scheduled` and `queue` methods or block-arrow properties, with or without `async`. The object can follow `export default` directly or be assigned to a `const` and exported with `export default handlers`. Either object form can use `satisfies ExportedHandler<Env>`.
- Async `scheduled` and `queue` methods in `export default class extends WorkerEntrypoint`.
- `event.waitUntil(run(event))` inside a `scheduled` or `queue` method on a Worker default-export object. The helper must be a preceding `async function run(...) { ... }` declaration in the same file. The scan stays silent on this helper shape under `Deno.cron`, event listeners and `WorkerEntrypoint`.

The scan flags a matching send unless it sees one of these `if` guards in the handler or scanned helper.

- An exit before the send, such as `if (await x(...)) return;`, `if (!(await x(...))) throw error;` or `if (await x(...)) continue;`. A `return` with a value also matches. A braced branch must end with the unconditional exit. The early-exit form also accepts an awaited call in a larger condition, such as `if (await redis.incr(key) > 5) return;`.
- The send inside the `if (await x(...)) { ... }` branch or the `if (!(await x(...))) { ... }` branch. Here the awaited call or its negation must be the whole condition.

Any awaited call in a matching guard passes the scan, whatever it does. Review must verify that the guard reads or enforces a stored send count or checks a stored event ID. A CI pass does not prove that a send is safe. Review checks the rest of this rule.

## What review verifies

**Reason for the scope limit.** Whether code runs unattended and which call reaches a person depend on deployment and the provider. For example, an Appwrite function triggered by an `appwrite.json` schedule falls outside the scan.

- Review direct sends the scan stays silent on, including `createPush`, `createSms`, other email SDKs, Python sends, scheduled Appwrite functions, webhook handlers, retries and alarms.
- Verify that caller-passed message IDs stay the same for each event across retries. A check against a stored event ID is a valid guard when it prevents a second send for that event.
- Follow calls through helpers or other modules to the provider send and verify a stored cap per period or one send per event.
- Check recorded send-limit debt. CI can pass with a recorded finding subject to [HE-DEBT-SHRINK-ONLY](requirements.md#he-debt-shrink-only). Remove the debt entry when the finding is fixed.
