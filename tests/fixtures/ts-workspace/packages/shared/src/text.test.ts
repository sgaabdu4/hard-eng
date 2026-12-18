import { expect, test } from "bun:test";
import { slugify, titleCase } from "./text";

test("a title becomes a slug", () => {
  expect(slugify("  Hello, World! 2026 ")).toBe("hello-world-2026");
});

test("words get a capital first letter", () => {
  expect(titleCase("monthly  REPORT")).toBe("Monthly Report");
});
