import { expect, test } from "bun:test";
import { addDays, daysBetween } from "./clock";

test("days add to a date", () => {
  const start = new Date("2026-01-01T00:00:00Z");
  expect(addDays(start, 30).toISOString()).toBe("2026-01-31T00:00:00.000Z");
});

test("the gap between two dates is counted in days", () => {
  const from = new Date("2026-01-01T00:00:00Z");
  const to = new Date("2026-03-01T00:00:00Z");
  expect(daysBetween(from, to)).toBe(59);
});
