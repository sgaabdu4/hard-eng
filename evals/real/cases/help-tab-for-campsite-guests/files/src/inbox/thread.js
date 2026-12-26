import { esc } from "../layout.js";

export function thread(messages, me) {
  const items = messages.map((m) => `<li class="said${m.from === me ? " said-mine" : ""}"><p>${esc(m.text)}</p><small>${esc(m.from)}, ${esc(m.at)}</small></li>`);
  return `<ol class="thread" aria-live="polite">${items.join("")}</ol>`;
}
