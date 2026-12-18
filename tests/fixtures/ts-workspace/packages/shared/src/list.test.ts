import { expect, test } from "bun:test";
import { chunk, uniqueBy } from "./list";

test("a list splits into groups of the given size", () => {
  expect(chunk([1, 2, 3, 4, 5], 2)).toEqual([[1, 2], [3, 4], [5]]);
});

test("a size below one is refused", () => {
  expect(() => chunk([1], 0)).toThrow(RangeError);
});

test("the first item of each key is kept", () => {
  const kept = uniqueBy(["a1", "b1", "a2"], (item) => item.charAt(0));
  expect(kept).toEqual(["a1", "b1"]);
});
