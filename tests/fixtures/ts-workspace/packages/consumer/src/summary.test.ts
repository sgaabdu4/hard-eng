import { expect, test } from "bun:test";
import { summarize } from "./summary";

test("a summary lists each line, the count and the total", () => {
  const text = summarize([
    { name: "Setup Fee", amount: 20 },
    { name: "Support", amount: 5.25 },
  ]);
  expect(text).toBe("setup-fee: 20.00\nsupport: 5.25\nlines: 2\ntotal cents: 2525");
});
