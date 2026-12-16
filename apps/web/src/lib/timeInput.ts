/**
 * Typed time entry (no picker, no wheel): the user types digits and the field normalises to "HH:MM".
 * "8" -> 08:00, "830" -> 08:30, "0830" / "8:30" / "08.30" -> 08:30, "2215" -> 22:15.
 */
const pad = (n: number): string => String(n).padStart(2, '0');

function build(h: number, m: number): string | null {
  if (!Number.isInteger(h) || !Number.isInteger(m) || h < 0 || h > 23 || m < 0 || m > 59) {
    return null;
  }
  return `${pad(h)}:${pad(m)}`;
}

/** Normalises typed text to "HH:MM"; null when it is not a valid time of day. Empty text is invalid too. */
export function parseTimeText(text: string): string | null {
  const s = text.trim();
  const separated = /^(\d{1,2})\s*[:.,\s]\s*(\d{2})$/.exec(s);
  if (separated !== null) {
    return build(Number(separated[1]), Number(separated[2]));
  }
  if (!/^\d{1,4}$/.test(s)) {
    return null;
  }
  if (s.length <= 2) {
    return build(Number(s), 0);
  }
  // 3 digits: H MM ("830"); 4 digits: HH MM ("2215").
  const split = s.length - 2;
  return build(Number(s.slice(0, split)), Number(s.slice(split)));
}

const STEP = 15;
const DAY = 24 * 60;

/**
 * ArrowUp/ArrowDown: moves to the next/previous quarter hour, wrapping around midnight.
 * Unparseable or empty text starts from 00:00.
 */
export function stepTime(text: string, direction: 1 | -1): string {
  const parsed = parseTimeText(text) ?? '00:00';
  const [h, m] = parsed.split(':').map(Number);
  const minutes = (h ?? 0) * 60 + (m ?? 0);
  const snapped = direction === 1 ? Math.floor(minutes / STEP) * STEP + STEP : Math.ceil(minutes / STEP) * STEP - STEP;
  const next = ((snapped % DAY) + DAY) % DAY;
  return `${pad(Math.floor(next / 60))}:${pad(next % 60)}`;
}
