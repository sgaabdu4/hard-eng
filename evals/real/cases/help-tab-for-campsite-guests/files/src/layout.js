export const esc = (text) => String(text).replace(/[&<>"]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" })[c]);

const icons = {
  tent: '<path d="M3 20 12 4l9 16M9 20l3-6 3 6"/>',
  pin: '<path d="M12 21s7-6 7-11a7 7 0 1 0-14 0c0 5 7 11 7 11Z"/><circle cx="12" cy="10" r="2"/>',
  bread: '<path d="M4 9a4 4 0 0 1 4-4h8a4 4 0 0 1 2 7v7H6v-7a4 4 0 0 1-2-3Z"/>',
  mail: '<path d="M3 6h18v12H3zM3 7l9 7 9-7"/>',
  lifebuoy: '<circle cx="12" cy="12" r="9"/><circle cx="12" cy="12" r="4"/><path d="M6 6l3 3M15 15l3 3M18 6l-3 3M9 15l-3 3"/>',
};

const tabs = {
  guest: [
    ["/stay", "My stay", "tent"],
    ["/map", "Map", "pin"],
    ["/bread", "Bread", "bread"],
  ],
  staff: [["/inbox", "Inbox", "mail"]],
};

export function layout(who, path, title, body) {
  const bar = tabs[who]
    .map(([href, name, icon]) => `<a href="${href}"${href === path ? ' aria-current="page"' : ""}><svg viewBox="0 0 24 24">${icons[icon]}</svg>${name}</a>`)
    .join("");
  return `<!doctype html><title>${esc(title)}</title><link rel="stylesheet" href="/style.css"><main><h1>${esc(title)}</h1>${body}</main><nav>${bar}</nav>`;
}
