import { Client, ID, Messaging } from "node-appwrite";

const messaging = new Messaging(new Client());

addEventListener("scheduled", async () => {
  await messaging.createEmail(ID.unique(), "Digest", "Ready");
});

addEventListener("queue", async () => {
  await messaging.createEmail(ID.unique(), "Digest", "Ready");
});

addEventListener("fetch", async () => {
  await messaging.createEmail(ID.unique(), "Digest", "Ready");
});
