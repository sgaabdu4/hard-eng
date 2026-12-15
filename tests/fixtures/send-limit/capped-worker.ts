import { Client, ID, Messaging } from "node-appwrite";

const messaging = new Messaging(new Client());

export default {
  async queue(_batch: MessageBatch, env: { LIMITS: KVNamespace }) {
    const count = Number(await env.LIMITS.get("sent_count"));
    if (count >= 5) return;
    await messaging.createEmail({ messageId: ID.unique(), subject: "Digest", content: "Ready" });
  },
};
