import assert from "node:assert/strict";
import { test } from "node:test";
import { post, render } from "../src/app.js";

test("every guest page has the guest tabs", async () => {
  for (const path of ["/stay", "/map", "/bread"]) assert.match(await render(path), /href="\/map"/);
});

test("an answer from staff shows in the inbox", async () => {
  assert.match(await post("/inbox", { text: "See you at the gate" }), /See you at the gate/);
});
