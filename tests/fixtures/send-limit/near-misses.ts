import { Client, ID, Messaging } from "node-appwrite";

const messaging = new Messaging(new Client());

export async function sendForNewRow(store: RowStore, row: JobRow) {
  if (await store.insertNew(row)) await sendPush();
}

export async function sendAfterMarking(store: RowStore, row: JobRow) {
  if (await store.markSentOnce(row.id)) await sendPush();
}

async function sendPush() {
  await messaging.createPush(ID.unique(), "Update", "Ready");
}

function dispatch(command: string) {
  return command === "notify" ? sendPush() : refreshRows();
}

export function handleRequest() {
  return dispatch("notify");
}

export async function scheduledByConfig() {
  await messaging.createEmail(ID.unique(), "Digest", "Ready");
}

Deno.cron("refresh", "0 * * * *", async () => {
  await dispatch("refresh");
});

Deno.cron("limited-attempts", "0 * * * *", async () => {
  const attempts = await store.readAttempts();
  if (attempts >= 5) return;
  await llm.messages.create({ prompt: "Summarize" });
});

Deno.cron("receipt", "0 * * * *", async () => {
  const event = await store.nextEvent();
  await messaging.createEmail(event.id, "Receipt", "Ready");
});

Deno.cron("once-per-fault", "0 * * * *", async () => {
  if (!(await store.claimOnce("active-fault"))) return;
  await messaging.createEmail(ID.unique(), "Alarm", "Investigate");
});

const endpoint = "https://api.resend.com/emails";

Deno.cron("hidden-sends", "0 * * * *", async () => {
  await injectedSender("Digest");
  await fetch(endpoint, { method: "POST" });
});

const interactiveHandlers = {
  async queue() {
    await messaging.createEmail(ID.unique(), "Help", "Ready");
  },
};

export function handleHelpRequest() {
  return interactiveHandlers.queue();
}

Deno.cron("known-email", "0 * * * *", async () => {
  await messaging.createEmail(ID.unique(), "Alarm", "Investigate");
});
