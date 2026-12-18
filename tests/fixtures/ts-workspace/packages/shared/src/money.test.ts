import { expect, test } from "bun:test";
import { addCents, formatCents, toCents } from "./money";

test("a decimal amount becomes whole cents", () => {
  expect(toCents(12.34)).toBe(1234 as ReturnType<typeof toCents>);
});

test("cents add and format with two digits", () => {
  const total = addCents(toCents(0.05), toCents(1.2));
  expect(formatCents(total)).toBe("1.25");
});

test("a negative amount keeps its sign", () => {
  expect(formatCents(toCents(-3.5))).toBe("-3.50");
});
