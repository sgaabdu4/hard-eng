export type Cents = number;

export function toCents(amount: number): Cents {
  return Math.round(amount * 100);
}

export function addCents(left: Cents, right: Cents): Cents {
  return left + right;
}

export function formatCents(value: Cents): string {
  const sign = value < 0 ? "-" : "";
  const absolute = Math.abs(value);
  const whole = Math.floor(absolute / 100);
  const fraction = String(absolute % 100).padStart(2, "0");
  return `${sign}${whole}.${fraction}`;
}
