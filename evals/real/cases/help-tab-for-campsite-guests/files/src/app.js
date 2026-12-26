import { bread, map, stay } from "./guest/pages.js";
import { answerGuest, inbox } from "./inbox/page.js";

const pages = { "/stay": stay, "/map": map, "/bread": bread, "/inbox": inbox };
const forms = { "/inbox": answerGuest, "/bread": (data, form) => (data.order = Object.keys(form)) };

export const example = () => ({
  guest: { name: "Runa", pitch: "14", until: "Sunday" },
  gate: "4471",
  bread: ["Rye", "Rolls", "Cinnamon buns"],
  messages: [
    { from: "Runa", text: "Can we stay one more night?", at: "09:12" },
    { from: "Staff", text: "Yes, pitch 14 is free until Monday.", at: "09:20" },
  ],
});

export async function render(path, data = example()) {
  if (!pages[path]) throw new Error(`no page ${path}`);
  return pages[path](data);
}

export async function post(path, form, data = example()) {
  await forms[path](data, form);
  return render(path, data);
}

if (process.argv[1] === import.meta.filename) console.log(await render(process.argv[2] ?? "/stay"));
