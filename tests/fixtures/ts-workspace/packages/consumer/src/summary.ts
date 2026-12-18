import { renderInvoiceLine, totalOf } from "@fixture/app-one";
import type { InvoiceLine } from "@fixture/app-one";

export function summarize(lines: readonly InvoiceLine[]): string {
  const rows = lines.map(renderInvoiceLine);
  return [...rows, `lines: ${rows.length}`, `total cents: ${totalOf(lines)}`].join("\n");
}
