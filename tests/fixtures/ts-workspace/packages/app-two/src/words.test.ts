import { expect, test } from "bun:test";
import { wordCount } from "./words";

test("words are counted across any spacing", () => {
  expect(wordCount("  one   two\nthree ")).toBe(3);
});

test("an empty text has no words", () => {
  expect(wordCount("   ")).toBe(0);
});
