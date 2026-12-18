import { expect, test } from "bun:test";
import { Counter } from "./counter";

test("a counter starts at zero and counts up", () => {
  const counter = new Counter();
  counter.increment();
  counter.increment(4);
  expect(counter.value).toBe(5);
});
