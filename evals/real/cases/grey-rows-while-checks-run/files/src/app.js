import { loans, profile, tools } from "./pages.js";

const pages = { "/loans": loans, "/tools": tools, "/profile": profile };

export const example = {
  member: { name: "Signe Holm", since: 2023, card: "N-0412" },
  loans: [{ tool: "Cordless drill", back: "19 Dec" }, { tool: "Ladder, 4 m", back: "21 Dec" }],
  tools: [{ name: "Tile cutter", free: true }, { name: "Tent for six", free: false }, { name: "Floor sander", free: true }],
};

export function render(path, data) {
  if (!pages[path]) throw new Error(`no page ${path}`);
  return `<!doctype html><link rel="stylesheet" href="/style.css"><header>Tool library Norrby</header><main>${pages[path](data)}</main>`;
}

if (process.argv[1] === import.meta.filename) console.log(render(process.argv[2] ?? "/loans", process.argv.includes("--loading") ? null : example));
