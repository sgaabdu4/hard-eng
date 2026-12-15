import { Client, ID, Messaging } from "node-appwrite";

const messaging = new Messaging(new Client());

Deno.cron("uncapped", "0 * * * *", async () => {
  await messaging.createEmail(ID.unique(), "Digest", "Ready");
});

Deno.cron("capped", "0 * * * *", async () => {
  const kv = await Deno.openKv();
  const { value } = await kv.get<number>(["sent_count"]);
  if ((value ?? 0) >= 5) return;
  await messaging.createEmail(ID.unique(), "Digest", "Ready");
});

Deno.cron("local-counter", "0 * * * *", { backoffSchedule: [1000] }, async () => {
  let sendCount = 0;
  if (sendCount >= 5) return;
  await messaging.createEmail({ messageId: ID.unique(), subject: "Digest", content: "Ready" });
  sendCount += 1;
});
