// Date helpers in Asia/Jerusalem, plus calendar navigation.
import { expect, type Page } from '@playwright/test';
import { t } from './i18n';

/** The current month in Asia/Jerusalem, as YYYY-MM. */
export function currentMonth(): string {
  return new Intl.DateTimeFormat('en-CA', { timeZone: 'Asia/Jerusalem', year: 'numeric', month: '2-digit' }).format(new Date());
}

export function addMonths(month: string, delta: number): string {
  const [y, m] = month.split('-').map(Number) as [number, number];
  const index = y * 12 + (m - 1) + delta;
  return `${Math.floor(index / 12)}-${String((index % 12) + 1).padStart(2, '0')}`;
}

/** A past month: one month before the current one. */
export function previousMonth(): string {
  return addMonths(currentMonth(), -1);
}

/** UTC instant (YYYY-MM-DDTHH:MM:SSZ) of a wall-clock time in Israel; the offset comes from the tz database. */
export function israelToUtc(date: string, hour: number, minute = 0): string {
  const wall = Date.parse(`${date}T${String(hour).padStart(2, '0')}:${String(minute).padStart(2, '0')}:00Z`);
  const offsetAt = (ms: number): number => {
    const parts = new Intl.DateTimeFormat('en-US', {
      timeZone: 'Asia/Jerusalem',
      hourCycle: 'h23',
      year: 'numeric',
      month: '2-digit',
      day: '2-digit',
      hour: '2-digit',
      minute: '2-digit',
      second: '2-digit',
    }).formatToParts(new Date(ms));
    const get = (type: string): number => Number(parts.find((p) => p.type === type)?.value);
    return Date.UTC(get('year'), get('month') - 1, get('day'), get('hour'), get('minute'), get('second')) - ms;
  };
  let utc = wall - offsetAt(wall);
  utc = wall - offsetAt(utc);
  return new Date(utc).toISOString().replace(/\.\d{3}Z$/, 'Z');
}

/** Opens the calendar, walks back to `month` and selects `day`. */
export async function openCalendarDay(page: Page, month: string, day: number): Promise<void> {
  await page.goto('/#/calendar');
  let at = currentMonth();
  while (at !== month) {
    await page.getByRole('button', { name: t('common.previous_month') }).click();
    at = addMonths(at, -1);
  }
  await page
    .locator('.calendar-day:not(.calendar-day-outside)')
    .filter({ has: page.locator('.calendar-day-number', { hasText: new RegExp(`^${day}$`) }) })
    .click();
  await expect(page.locator('#day-panel-title')).toBeVisible();
}
