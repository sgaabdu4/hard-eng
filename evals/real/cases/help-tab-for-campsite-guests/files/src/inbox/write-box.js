import { esc } from "../layout.js";

export function writeBox(action, label) {
  return `<form class="write" method="post" action="${esc(action)}"><textarea name="text" rows="1" maxlength="600" required aria-label="${esc(label)}" placeholder="${esc(label)}"></textarea><button>Send</button></form>`;
}
