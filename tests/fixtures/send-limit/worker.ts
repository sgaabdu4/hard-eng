import { Client, ID, Messaging } from "node-appwrite";

const messaging = new Messaging(new Client());

export default {
  async scheduled() {
    await messaging.createEmail({ messageId: ID.unique(), subject: "Digest", content: "Ready" });
  },
  async queue() {
    await messaging.createEmail({ messageId: ID.unique(), subject: "Digest", content: "Ready" });
  },
};
