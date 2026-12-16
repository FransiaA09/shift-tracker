/**
 * Time helpers. Instants are UTC; everything the user sees or types is Asia/Jerusalem wall-clock time.
 * Offsets come from the browser's time-zone database (Intl), never typed by hand.
 */
export const TIME_ZONE = 'Asia/Jerusalem';
const MINUTE_MS = 60_000;
const DAY_MS = 86_400_000;

const partsFormat = new Intl.DateTimeFormat('en-US', {
  timeZone: TIME_ZONE,
  year: 'numeric',
  month: '2-digit',
  day: '2-digit',
  hour: '2-digit',
  minute: '2-digit',
  second: '2-digit',
  hourCycle: 'h23',
});

export interface WallClock {
  readonly year: number;
  readonly month: number;
  readonly day: number;
  readonly hour: number;
  readonly minute: number;
  readonly second: number;
}

/** Asia/Jerusalem wall-clock fields of an instant. */
export function wallClock(instant: Date): WallClock {
  const get = (type: Intl.DateTimeFormatPartTypes): number => {
    const part = partsFormat.formatToParts(instant).find((p) => p.type === type);
    return Number(part?.value ?? '0');
  };
  return { year: get('year'), month: get('month'), day: get('day'), hour: get('hour') % 24, minute: get('minute'), second: get('second') };
}

const pad = (n: number, width = 2): string => String(n).padStart(width, '0');

/** YYYY-MM-DD of an instant in Asia/Jerusalem. */
export function jerusalemDate(instant: Date): string {
  const w = wallClock(instant);
  return `${pad(w.year, 4)}-${pad(w.month)}-${pad(w.day)}`;
}

/** HH:MM of an instant in Asia/Jerusalem. */
export function jerusalemTime(instant: Date): string {
  const w = wallClock(instant);
  return `${pad(w.hour)}:${pad(w.minute)}`;
}

function offsetMs(instantMs: number): number {
  const w = wallClock(new Date(instantMs));
  const asUtc = Date.UTC(w.year, w.month - 1, w.day, w.hour, w.minute, w.second);
  return asUtc - Math.floor(instantMs / 1000) * 1000;
}

/** Converts an Asia/Jerusalem date and HH:MM to a UTC instant (handles both clock-change days). */
export function zonedToUtc(date: string, time: string): Date {
  const [y, mo, d] = date.split('-').map(Number);
  const [h, mi] = time.split(':').map(Number);
  const guess = Date.UTC(y ?? 1970, (mo ?? 1) - 1, d ?? 1, h ?? 0, mi ?? 0);
  const first = guess - offsetMs(guess);
  const second = guess - offsetMs(first);
  return new Date(second);
}

/** ISO-8601 UTC without milliseconds, as in the contract: 2026-12-16T06:00:00Z. */
export function toIsoUtc(instant: Date): string {
  return `${instant.toISOString().slice(0, 19)}Z`;
}

/** Adds days to a YYYY-MM-DD date (calendar arithmetic, no time zone involved). */
export function addDays(date: string, days: number): string {
  const [y, m, d] = date.split('-').map(Number);
  return new Date(Date.UTC(y ?? 1970, (m ?? 1) - 1, (d ?? 1) + days)).toISOString().slice(0, 10);
}

/** Day of week of a YYYY-MM-DD date, 0 = Sunday. */
export function weekday(date: string): number {
  const [y, m, d] = date.split('-').map(Number);
  return new Date(Date.UTC(y ?? 1970, (m ?? 1) - 1, d ?? 1)).getUTCDay();
}

/** YYYY-MM of a YYYY-MM-DD date. */
export function monthOf(date: string): string {
  return date.slice(0, 7);
}

/** Adds months to a YYYY-MM month. */
export function addMonths(month: string, delta: number): string {
  const [y, m] = month.split('-').map(Number);
  const d = new Date(Date.UTC(y ?? 1970, (m ?? 1) - 1 + delta, 1));
  return d.toISOString().slice(0, 7);
}

/** Every date of a Sunday-first month grid: whole weeks covering the month. */
export function monthGrid(month: string): string[] {
  const first = `${month}-01`;
  const start = addDays(first, -weekday(first));
  const lastOfMonth = addDays(`${addMonths(month, 1)}-01`, -1);
  const end = addDays(lastOfMonth, 6 - weekday(lastOfMonth));
  const days: string[] = [];
  for (let d = start; d <= end; d = addDays(d, 1)) {
    days.push(d);
  }
  return days;
}

/** The Sunday that starts the week of a date (weeks start on Sunday). */
export function weekStartOf(date: string): string {
  return addDays(date, -weekday(date));
}

/** True for a real YYYY-MM-DD calendar date. */
export function isIsoDate(text: string): boolean {
  return /^\d{4}-\d{2}-\d{2}$/.test(text) && addDays(text, 0) === text;
}

/** Whole minutes between two instants. */
export function minutesBetween(start: Date, end: Date): number {
  return Math.floor((end.getTime() - start.getTime()) / MINUTE_MS);
}

/** Noon UTC of a date: a safe instant for date-only formatting. */
function noonUtc(date: string): Date {
  const [y, m, d] = date.split('-').map(Number);
  return new Date(Date.UTC(y ?? 1970, (m ?? 1) - 1, d ?? 1, 12));
}

const hebrewDateFormat = new Intl.DateTimeFormat('he-IL', { calendar: 'hebrew', day: 'numeric', month: 'long', timeZone: 'UTC' });
const longDateFormat = new Intl.DateTimeFormat('he-IL', { weekday: 'long', day: 'numeric', month: 'long', year: 'numeric', timeZone: 'UTC' });
const shortDateFormat = new Intl.DateTimeFormat('he-IL', { day: 'numeric', month: 'numeric', year: 'numeric', timeZone: 'UTC' });
const monthTitleFormat = new Intl.DateTimeFormat('he-IL', { month: 'long', year: 'numeric', timeZone: 'UTC' });
const weekdayNarrowFormat = new Intl.DateTimeFormat('he-IL', { weekday: 'narrow', timeZone: 'UTC' });
const weekdayLongFormat = new Intl.DateTimeFormat('he-IL', { weekday: 'long', timeZone: 'UTC' });

const dayMonthFormat = new Intl.DateTimeFormat('he-IL', { day: 'numeric', month: 'long', year: 'numeric', timeZone: 'UTC' });
const dayShortFormat = new Intl.DateTimeFormat('he-IL', { day: 'numeric', month: 'numeric', timeZone: 'UTC' });

/** A date range such as "13–19 בדצמבר 2026" (Intl collapses the shared month and year). */
export function formatDateRange(from: string, to: string): string {
  return dayMonthFormat.formatRange(noonUtc(from), noonUtc(to));
}

/** Day and month only, e.g. "13.12". */
export function formatDayMonth(date: string): string {
  return dayShortFormat.format(noonUtc(date));
}

export function weekdayLong(date: string): string {
  return weekdayLongFormat.format(noonUtc(date));
}

/** Hebrew calendar date (D9), e.g. "6 בטבת". */
export function hebrewDate(date: string): string {
  return hebrewDateFormat.format(noonUtc(date));
}

export function formatLongDate(date: string): string {
  return longDateFormat.format(noonUtc(date));
}

export function formatShortDate(date: string): string {
  return shortDateFormat.format(noonUtc(date));
}

export function formatMonthTitle(month: string): string {
  return monthTitleFormat.format(noonUtc(`${month}-01`));
}

/** Sunday-first weekday names: narrow (for the grid) and long (for screen readers). */
export function weekdayNames(): { narrow: string; long: string }[] {
  // 2026-01-04 is a Sunday.
  return Array.from({ length: 7 }, (_, i) => {
    const d = noonUtc(addDays('2026-01-04', i));
    return { narrow: weekdayNarrowFormat.format(d), long: weekdayLongFormat.format(d) };
  });
}

/** H:MM duration from integer minutes, e.g. 510 -> "8:30". */
export function formatDuration(minutes: number): string {
  const sign = minutes < 0 ? '-' : '';
  const abs = Math.abs(minutes);
  return `${sign}${Math.floor(abs / 60)}:${pad(abs % 60)}`;
}

/** H:MM:SS for the running clock timer. */
export function formatElapsed(ms: number): string {
  const total = Math.max(0, Math.floor(ms / 1000));
  return `${Math.floor(total / 3600)}:${pad(Math.floor(total / 60) % 60)}:${pad(total % 60)}`;
}

export const TWELVE_HOURS_MS = 12 * 60 * MINUTE_MS;
export { DAY_MS };
