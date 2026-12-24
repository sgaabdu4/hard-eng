import { expect, test } from "bun:test";

test("a stored snapshot keeps its form", () => {
  const order = { total: 3.5, lines: ["tea", { "a key": null }], at: new Date(0), of: new Map([["x", 1n]]) };
  expect(order).toMatchSnapshot();
});

test("an inline snapshot keeps its form", () => {
  expect("a\n`b`").toMatchInlineSnapshot(`
    "a
    \`b\`"
  `);
});

test("the text of an error keeps its form", () => {
  expect(() => {
    throw new TypeError("no price");
  }).toThrowErrorMatchingInlineSnapshot(`"no price"`);
});
