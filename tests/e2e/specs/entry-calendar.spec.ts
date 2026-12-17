// Journeys: add a workplace and back-fill shifts in a past month from the entry screen; edit and
// delete a shift from the calendar; mark a day as vacation on the calendar.
import { expect, test, totalsShowHours, uniqueName } from '../support/fixtures';
import { re, t } from '../support/i18n';
import { israelToUtc, openCalendarDay, previousMonth } from '../support/dates';

test('add a workplace, then back-fill a past month from the entry screen', async ({ page, api }) => {
  const name = uniqueName('E2E backfill');
  const month = previousMonth();

  // Add the workplace through the form.
  await page.goto('/#/workplaces');
  await page.getByRole('button', { name: t('workplaces.add') }).click();
  await page.getByLabel(t('workplaces.name'), { exact: true }).fill(name);
  await page.getByLabel(t('workplaces.start_date')).fill(`${month.slice(0, 4)}-01-01`);
  await page.getByLabel(t('workplaces.initial_rate')).fill('50');
  await page.getByRole('button', { name: t('common.save') }).click();
  await expect(page.getByRole('heading', { name })).toBeVisible();
  const w = await api.workplaceByName(name);
  api.track(w);

  // Back-fill two consecutive days without leaving the form.
  await page.goto('/#/entry');
  await page.getByLabel(t('common.workplace')).selectOption({ label: name });
  const date = page.getByLabel(t('shift_form.date'));
  await date.fill(`${month}-02`);
  await page.getByLabel(t('shift_form.start'), { exact: true }).fill('0800');
  await page.getByLabel(t('shift_form.end'), { exact: true }).fill('1600');
  await expect(page.getByText(t('shift_form.duration', { duration: '8:00' }))).toBeVisible();
  await page.getByRole('button', { name: t('shift_form.add') }).click();
  const savedPrefix = re(t('shift_form.saved').split('{')[0] ?? '');
  await expect(page.locator('.form-status')).toHaveText(savedPrefix);
  // The form moved to the next day and kept the hours.
  await expect(date).toHaveValue(`${month}-03`);
  await expect(page.getByLabel(t('shift_form.start'), { exact: true })).toHaveValue('08:00');
  await page.getByRole('button', { name: t('shift_form.add') }).click();
  await expect(date).toHaveValue(`${month}-04`);

  // Month totals refresh live on the same screen.
  await expect(totalsShowHours(page, name, '16:00')).toBeVisible();

  const shifts = await api.shiftsOf(w.id, `${month}-01`, `${month}-28`);
  expect(shifts).toHaveLength(2);
  expect(shifts.map((s) => s.start_utc)).toEqual([israelToUtc(`${month}-02`, 8), israelToUtc(`${month}-03`, 8)]);
});

test('edit and delete a shift from the calendar', async ({ page, api }) => {
  const name = uniqueName('E2E calendar');
  const month = previousMonth();
  const w = await api.createWorkplace(name);
  await api.putShift(w.id, israelToUtc(`${month}-10`, 8), israelToUtc(`${month}-10`, 16));

  await openCalendarDay(page, month, 10);
  const item = page.locator('.shift-item').filter({ hasText: name });
  await expect(item).toContainText('08:00–16:00');
  await expect(item).toContainText('(8:00)');

  // Edit: later end.
  await item.getByRole('button', { name: t('calendar.edit_shift', { range: '08:00–16:00' }) }).click();
  await page.getByLabel(t('shift_form.end'), { exact: true }).fill('1730');
  await page.getByRole('button', { name: t('common.save'), exact: true }).first().click();
  await expect(item).toContainText('08:00–17:30');
  await expect(item).toContainText('(9:30)');
  let shifts = await api.shiftsOf(w.id, `${month}-10`, `${month}-10`);
  expect(shifts).toHaveLength(1);
  expect(shifts[0]?.end_utc).toBe(israelToUtc(`${month}-10`, 17, 30));

  // Delete (two steps).
  await item.getByRole('button', { name: t('calendar.edit_shift', { range: '08:00–17:30' }) }).click();
  await page.getByRole('button', { name: t('common.delete'), exact: true }).click();
  await page.getByRole('button', { name: t('shift_form.confirm_delete') }).click();
  await expect(item).toHaveCount(0);
  shifts = await api.shiftsOf(w.id, `${month}-10`, `${month}-10`);
  expect(shifts).toHaveLength(0);
});

test('mark a day as vacation on the calendar', async ({ page, api }) => {
  const name = uniqueName('E2E vacation');
  const month = previousMonth();
  const w = await api.createWorkplace(name);

  await openCalendarDay(page, month, 12);
  await page.getByRole('button', { name: t('day_marks.add_vacation') }).click();
  const form = page.locator('form').filter({ has: page.getByRole('heading', { name: t('day_marks.add_vacation') }) });
  await form.getByLabel(t('day_marks.workplace_optional')).selectOption({ label: name });
  await form.getByLabel(t('day_marks.note')).fill('e2e');
  await form.getByRole('button', { name: t('common.save') }).click();
  await expect(page.getByText(t('day_marks.saved'))).toBeVisible();

  const marks = (await api.dayMarks(month)).filter((m) => m.workplace_id === w.id);
  api.createdMarks.push(...marks.map((m) => m.id));
  expect(marks).toEqual([expect.objectContaining({ date: `${month}-12`, kind: 'vacation' })]);

  // The day cell carries the mark, and its accessible name says so.
  const cell = page.locator('.calendar-day:not(.calendar-day-outside)').filter({ has: page.locator('.calendar-day-number', { hasText: /^12$/ }) });
  await expect(cell.locator('.calendar-mark')).toHaveText(t('day_marks.kind_vacation'));
  await expect(cell).toHaveAttribute('aria-label', re(t('day_marks.kind_vacation')));
});
