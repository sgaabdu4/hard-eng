import { esc, layout } from "../layout.js";

export function stay(data) {
  const { name, pitch, until } = data.guest;
  return layout("guest", "/stay", `Welcome, ${name}`, `<p>Pitch ${esc(pitch)}, until ${esc(until)}.</p><p>Gate code: ${esc(data.gate)}</p>`);
}

export function map() {
  return layout("guest", "/map", "Map", '<img src="/map.svg" alt="The campsite, with the lake in the north">');
}

export function bread(data) {
  const kinds = data.bread.map((b) => `<li><label><input type="checkbox" name="${esc(b)}"> ${esc(b)}</label></li>`).join("");
  return layout("guest", "/bread", "Bread for tomorrow", `<form method="post" action="/bread"><ul>${kinds}</ul><button>Order</button></form>`);
}
