import { describe, expect, it } from 'vitest';
import {
  addDays,
  addMonths,
  formatDuration,
  formatElapsed,
  hebrewDate,
  jerusalemDate,
  jerusalemTime,
  minutesBetween,
  monthGrid,
  toIsoUtc,
  weekday,
  weekdayNames,
  zonedToUtc,
} from './time';

describe('Asia/Jerusalem conversions', () => {
  it('converts winter (UTC+2) and summer (UTC+3) wall-clock times', () => {
    expect(toIsoUtc(zonedToUtc('2026-12-16', '08:00'))).toBe('2026-12-16T06:00:00Z');
    expect(toIsoUtc(zonedToUtc('2026-07-01', '08:00'))).toBe('2026-07-01T05:00:00Z');
  });

  it('handles both 2026 clock-change days (offsets from the tz database)', () => {
    // Spring forward on Friday 2026-03-27: a shift 00:00-06:00 lasts 5 real hours.
    const springStart = zonedToUtc('2026-03-27', '00:00');
    const springEnd = zonedToUtc('2026-03-27', '06:00');
    expect(minutesBetween(springStart, springEnd)).toBe(300);
    // Fall back on Sunday 2026-10-25: a shift 00:00-06:00 lasts 7 real hours.
    const fallStart = zonedToUtc('2026-10-25', '00:00');
    const fallEnd = zonedToUtc('2026-10-25', '06:00');
    expect(minutesBetween(fallStart, fallEnd)).toBe(420);
  });

  it('shows UTC instants as Jerusalem dates and times, across midnight', () => {
    const instant = new Date('2026-12-16T22:30:00Z');
    expect(jerusalemDate(instant)).toBe('2026-12-17');
    expect(jerusalemTime(instant)).toBe('00:30');
  });

  it('round-trips date and time', () => {
    const instant = zonedToUtc('2026-05-10', '23:45');
    expect(jerusalemDate(instant)).toBe('2026-05-10');
    expect(jerusalemTime(instant)).toBe('23:45');
  });
});

describe('calendar arithmetic', () => {
  it('adds days and months across boundaries', () => {
    expect(addDays('2026-12-31', 1)).toBe('2027-01-01');
    expect(addDays('2026-03-01', -1)).toBe('2026-02-28');
    expect(addMonths('2026-01', -1)).toBe('2025-12');
    expect(addMonths('2026-12', 1)).toBe('2027-01');
  });

  it('builds a Sunday-first grid of whole weeks covering the month', () => {
    const grid = monthGrid('2026-12');
    expect(grid.length % 7).toBe(0);
    expect(weekday(grid[0] ?? '')).toBe(0);
    expect(weekday(grid[grid.length - 1] ?? '')).toBe(6);
    expect(grid).toContain('2026-12-01');
    expect(grid).toContain('2026-12-31');
    expect(grid[0]).toBe('2026-11-29');
  });

  it('names weekdays starting on Sunday', () => {
    const names = weekdayNames();
    expect(names).toHaveLength(7);
    expect(names[0]?.long).toBe(new Intl.DateTimeFormat('he-IL', { weekday: 'long', timeZone: 'UTC' }).format(new Date('2026-01-04T12:00:00Z')));
  });

  it('shows the Hebrew calendar date (D9)', () => {
    // 2026-12-16 is 6 Tevet 5787.
    const value = hebrewDate('2026-12-16');
    expect(value.startsWith('6 ')).toBe(true);
    expect(value).toMatch(/[א-ת]/);
  });
});

describe('durations', () => {
  it('formats minutes and elapsed time', () => {
    expect(formatDuration(510)).toBe('8:30');
    expect(formatDuration(5)).toBe('0:05');
    expect(formatElapsed(3_723_000)).toBe('1:02:03');
  });
});
