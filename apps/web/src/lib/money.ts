/** Money is integer agorot everywhere; this is the only place that converts for display or input. */
const shekel = new Intl.NumberFormat('he-IL', { style: 'currency', currency: 'ILS' });

export function formatAgorot(agorot: number): string {
  return shekel.format(agorot / 100);
}

/**
 * Parses a shekel amount typed by the user ("45", "45.5", "45.50", "1,234.50") into integer agorot
 * without floating point. Returns null when the text is not a non-negative amount with at most 2 decimals.
 */
export function parseShekelsToAgorot(text: string): number | null {
  const cleaned = text.trim().replace(/[,\s₪]/g, '');
  const match = /^(\d{1,9})(?:\.(\d{0,2}))?$/.exec(cleaned);
  if (match === null) {
    return null;
  }
  const whole = Number(match[1]);
  const fraction = Number((match[2] ?? '').padEnd(2, '0'));
  return whole * 100 + fraction;
}

/** Agorot as a plain editable amount, e.g. 4550 -> "45.50". */
export function agorotToInput(agorot: number): string {
  return `${Math.floor(agorot / 100)}.${String(agorot % 100).padStart(2, '0')}`;
}

/** Overtime rate in basis points as a percentage label value, e.g. 12500 -> "125%". */
export function formatBasisPoints(bp: number): string {
  return `${bp / 100}%`;
}

const wholeShekels = new Intl.NumberFormat('he-IL', { maximumFractionDigits: 0 });

/** Whole shekels without the currency sign, for chart axes whose title names the unit, e.g. 500000 -> "5,000". */
export function formatShekelsAxis(agorot: number): string {
  return wholeShekels.format(Math.round(agorot / 100));
}
