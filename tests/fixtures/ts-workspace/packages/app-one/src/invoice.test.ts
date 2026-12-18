import { expect, test } from "bun:test";
import { formatCents } from "@fixture/shared";
import { renderInvoiceLine, totalOf } from "./invoice";

test("a line shows its slug and its amount", () => {
  expect(renderInvoiceLine({ name: "Monthly Plan", amount: 9.5 })).toBe("monthly-plan: 9.50");
});

test("the total adds every line", () => {
  const total = totalOf([
    { name: "a", amount: 1.1 },
    { name: "b", amount: 2.2 },
  ]);
  expect(formatCents(total)).toBe("3.30");
});
