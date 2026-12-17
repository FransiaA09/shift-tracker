/** Credit points are stored as integer hundredths (225 = 2.25); this converts without floating point. */
export const MAX_CREDIT_POINTS_HUNDREDTHS = 10_000;

/** Parses "2.25", "2,25", "3" or "2.5" into hundredths; null when not a number in 0..100 with at most 2 decimals. */
export function parseCreditPoints(text: string): number | null {
  const match = /^(\d{1,3})(?:[.,](\d{0,2}))?$/.exec(text.trim());
  if (match === null) {
    return null;
  }
  const value = Number(match[1]) * 100 + Number((match[2] ?? '').padEnd(2, '0'));
  return value <= MAX_CREDIT_POINTS_HUNDREDTHS ? value : null;
}

/** Hundredths as a short label or input value, e.g. 225 -> "2.25", 250 -> "2.5", 300 -> "3". */
export function formatCreditPoints(hundredths: number): string {
  const whole = Math.floor(hundredths / 100);
  const fraction = String(hundredths % 100).padStart(2, '0').replace(/0+$/, '');
  return fraction === '' ? String(whole) : `${whole}.${fraction}`;
}
