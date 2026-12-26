import assert from "node:assert/strict";
import { test } from "node:test";
import { example, render } from "../src/app.js";

test("the loans page lists every loan", () => {
  const page = render("/loans", example);
  for (const loan of example.loans) assert.ok(page.includes(loan.tool));
});

test("every page has its title before the data is there", () => {
  for (const path of ["/loans", "/tools", "/profile"]) assert.match(render(path, null), /<h1>/);
});
