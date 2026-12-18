import { addCents, formatCents, slugify, toCents } from "@fixture/shared";
import type { Cents } from "@fixture/shared";

export interface InvoiceLine {
  readonly name: string;
  readonly amount: number;
}

export function renderInvoiceLine(line: InvoiceLine): string {
  return `${slugify(line.name)}: ${formatCents(toCents(line.amount))}`;
}

export function totalOf(lines: readonly InvoiceLine[]): Cents {
  return lines.reduce((sum, line) => addCents(sum, toCents(line.amount)), toCents(0));
}
