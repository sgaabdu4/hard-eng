import { esc, layout } from "../layout.js";
import { thread } from "./thread.js";
import { writeBox } from "./write-box.js";

export function inbox(data) {
  const body = `<h2>${esc(data.guest.name)}, pitch ${esc(data.guest.pitch)}</h2>${thread(data.messages, "Staff")}${writeBox("/inbox", "Answer the guest")}`;
  return layout("staff", "/inbox", "Inbox", body);
}

export function answerGuest(data, form) {
  data.messages.push({ from: "Staff", text: form.text, at: "now" });
}
