// Reads Markdown on stdin and prints a line for each heading, item and row and for each line of a paragraph, from the parser of Bun.
// Of a code block only its comments stay: a call says how to write it, and not what it does.
const line = (mark) => (words) => `\n${mark}${words}\n`;
const said = Bun.markdown.render(await Bun.stdin.text(), {
  heading: line("# "),
  listItem: line("- "),
  tr: line("| "),
  td: (words) => `${words} | `,
  th: (words) => `${words} | `,
  paragraph: line(""),
  codespan: (words) => `\`${words}\``,
  code: (words) => [...words.matchAll(/(?<!:)\/\/(.*)/g)].map(([, comment]) => `\n${comment.trim()}\n`).join(""),
});
console.log(JSON.stringify(said.split("\n").filter((one) => one.trim())));
