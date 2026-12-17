// T5.5 regression: shifts across Israel's 2026 clock changes get the real elapsed minutes, in the
// entry form, the month totals, the calendar and the API. The rules crate covers the same dates in
// crates/rules/tests/hours_engine.rs (tz_database_has_the_2025_and_2026_israeli_clock_changes,
// local_days_on_clock_change_dates_have_23_and_25_hours) and the golden case
// tests/golden/hours/clock_change_spring_2026.json.
import { expect, test, totalsShowHours, uniqueName } from '../support/fixtures';
import { re, t } from '../support/i18n';
import { openCalendarDay } from '../support/dates';

const cases = [
  // Spring forward: Fri 2026-03-27 02:00 -> 03:00. 22:00 to 06:00 is 7 real hours.
  { label: 'spring forward', date: '2026-03-26', next: '2026-03-27', minutes: 420, shown: '7:00', startUtc: '2026-03-26T20:00:00Z', endUtc: '2026-03-27T03:00:00Z' },
  // Fall back: Sun 2026-10-25 02:00 -> 01:00. 22:00 to 06:00 is 9 real hours.
  { label: 'fall back', date: '2026-10-24', next: '2026-10-25', minutes: 540, shown: '9:00', startUtc: '2026-10-24T19:00:00Z', endUtc: '2026-10-25T04:00:00Z' },
] as const;

for (const c of cases) {
  test(`overnight shift across the ${c.label} change counts ${c.minutes} minutes`, async ({ page, api }) => {
    const name = uniqueName('E2E dst');
    const w = await api.createWorkplace(name);

    await page.goto('/#/entry');
    await page.getByLabel(t('common.workplace')).selectOption({ label: name });
    await page.getByLabel(t('shift_form.date')).fill(c.date);
    await page.getByLabel(t('shift_form.start'), { exact: true }).fill('2200');
    await page.getByLabel(t('shift_form.end'), { exact: true }).fill('0600');
    await expect(page.getByText(t('shift_form.duration_overnight', { duration: c.shown }))).toBeVisible();
    await page.getByRole('button', { name: t('shift_form.add') }).click();
    await expect(page.locator('.form-status')).toHaveText(re(t('shift_form.saved').split('{')[0] ?? ''));

    // The month totals on the same screen, from the rules engine.
    await expect(totalsShowHours(page, name, c.shown)).toBeVisible();

    const shifts = await api.shiftsOf(w.id, c.date, c.date);
    expect(shifts).toHaveLength(1);
    expect(shifts[0]?.start_utc).toBe(c.startUtc);
    expect(shifts[0]?.end_utc).toBe(c.endUtc);
    expect(await api.workedMinutes(w.id, c.date, c.next)).toBe(c.minutes);

    await openCalendarDay(page, c.date.slice(0, 7), Number(c.date.slice(8)));
    await expect(page.locator('.shift-item').filter({ hasText: name })).toContainText(`(${c.shown})`);
  });
}
