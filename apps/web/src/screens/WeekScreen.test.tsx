import { cleanup, fireEvent, screen, waitFor, within } from '@testing-library/react';
import axe from 'axe-core';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { t } from '../i18n';
import { formatAgorot } from '../lib/money';
import { formatDateRange, formatDayMonth, formatLongDate, hebrewDate, weekdayLong } from '../lib/time';
import { createFakeServer, workplaceFixture } from '../test/fakeServer';
import { renderApp } from '../test/renderApp';
import { applyRootAttributes } from '../test/setupDocument';

const HOLIDAY = String.fromCodePoint(0x5d7, 0x5e0, 0x5d5, 0x5db, 0x5d4);
/** Money strings contain a no-break space; match the exact text instead of the collapsed one. */
const RAW = { normalizer: (text: string) => text };
const WEEK = '/api/totals?from=2026-12-06&to=2026-12-12';

function setup() {
  const server = createFakeServer();
  server.state.workplaces.push(workplaceFixture(), workplaceFixture({ id: 2, name: 'Beta', colour: '#c2410c' }));
  server.state.holidays.push({ date: '2026-12-05', key: 'hanukkah', name_he: HOLIDAY, kind: 'observance' });
  server.state.holidays.push({ date: '2026-12-08', key: 'hanukkah', name_he: HOLIDAY, kind: 'observance' });
  server.state.shifts.set('s1', {
    id: 's1',
    workplace_id: 2,
    start_utc: '2026-12-10T06:00:00Z',
    end_utc: '2026-12-10T16:00:00Z',
    break_minutes: 0,
    source: 'manual',
    note: null,
    updated_at: 'x',
  });
  // Deliberately not the sum of anything: the screen must show exactly what the server says.
  server.state.rangeTotals = {
    workplaces: [
      {
        workplace_id: 2,
        worked_minutes: 600,
        regular_minutes: 480,
        overtime_minutes: [
          { kind: 'overtime', rate_bp: 12_500, minutes: 120 },
          { kind: 'rest_day_overtime', rate_bp: 20_000, minutes: 0 },
        ],
        gross_agorot: 123_456,
        weeks: [{ week_start: '2026-12-06', worked_minutes: 600, gross_agorot: 123_456 }],
        days: [{ date: '2026-12-10', worked_minutes: 600, gross_agorot: 98_765, night_work: false, hourly_rate_agorot: 5000 }],
      },
    ],
    combined: { worked_minutes: 600, gross_agorot: 123_456, weeks: [{ week_start: '2026-12-06', worked_minutes: 600, gross_agorot: 123_456 }] },
    params_version: '2026.2',
    unverified_params: [],
  };
  return server;
}

const totalsCalls = (server: ReturnType<typeof setup>, path = WEEK): number => server.state.calls.filter((c) => c.path === path).length;

beforeEach(() => {
  applyRootAttributes(document);
  localStorage.clear();
  vi.useFakeTimers({ shouldAdvanceTime: true, toFake: ['Date'] });
  vi.setSystemTime(new Date('2026-12-16T10:00:00Z'));
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
});

describe('week screen', () => {
  it('opens a chosen week from the calendar row and from a day', async () => {
    window.location.hash = '#/calendar';
    const server = setup();
    await renderApp(server);
    await screen.findAllByText(HOLIDAY);
    fireEvent.click(screen.getByRole('link', { name: t('calendar.open_week', { range: formatDateRange('2026-12-06', '2026-12-12') }) }));
    await screen.findByRole('heading', { level: 1, name: t('screens.week.title') });
    expect(window.location.hash).toBe('#/week/2026-12-06');
    await waitFor(() => {
      expect(totalsCalls(server)).toBe(1);
    });
    expect(server.state.calls.map((c) => c.path)).toContain('/api/shifts?from=2026-12-06&to=2026-12-12');
    expect(screen.getByText(formatDateRange('2026-12-06', '2026-12-12'))).toBeTruthy();

    window.location.hash = '#/calendar';
    await screen.findByRole('heading', { level: 1, name: t('screens.calendar.title') });
    fireEvent.click(screen.getByRole('button', { name: new RegExp(`^${formatLongDate('2026-12-16')}`) }));
    fireEvent.click(screen.getByRole('link', { name: t('calendar.open_day_week') }));
    await screen.findByRole('heading', { level: 1, name: t('screens.week.title') });
    expect(window.location.hash).toBe('#/week/2026-12-13');
  });

  it("shows the server's numbers: hours, estimated gross, overtime per rate and per-day gross", async () => {
    window.location.hash = '#/week/2026-12-06';
    const server = setup();
    await renderApp(server);
    const summary = await screen.findByRole('region', { name: t('week.summary_label') });
    await within(summary).findByText(formatAgorot(123_456), RAW);
    expect(within(summary).getByText('10:00')).toBeTruthy();
    expect(within(summary).getByText(t('week.estimate_note'))).toBeTruthy();
    expect(within(summary).getByText(t('week.overtime', { rate: '125%' }))).toBeTruthy();
    expect(within(summary).getByText(t('week.rest_day_overtime', { rate: '200%' }))).toBeTruthy();
    expect(within(summary).getByText('2:00')).toBeTruthy();
    // The day's gross comes from days[], not from the week total.
    const days = screen.getByRole('list', { name: t('week.days_label') });
    expect(within(days).getAllByRole('listitem', { hidden: false }).filter((li) => li.classList.contains('week-day'))).toHaveLength(7);
    expect(within(days).getByText(formatAgorot(98_765), RAW)).toBeTruthy();
    expect(within(days).getAllByText(HOLIDAY)).toHaveLength(1);
    expect(screen.getByText(t('week.hebrew_start', { hebrew: hebrewDate('2026-12-06'), hebrew_end: hebrewDate('2026-12-12') }))).toBeTruthy();
  });

  it('edits a shift in place and reloads the week totals', async () => {
    window.location.hash = '#/week/2026-12-06';
    const server = setup();
    await renderApp(server);
    await screen.findByText(formatAgorot(123_456), RAW);
    expect(totalsCalls(server)).toBe(1);
    fireEvent.click(screen.getByRole('button', { name: new RegExp(t('week.edit_shift', { range: '08:00–18:00' })) }));
    fireEvent.change(screen.getByLabelText(t('shift_form.end')), { target: { value: '1700' } });
    fireEvent.click(screen.getByRole('button', { name: t('common.save') }));
    await waitFor(() => {
      expect(server.state.shifts.get('s1')?.end_utc).toBe('2026-12-10T15:00:00Z');
    });
    await waitFor(() => {
      expect(totalsCalls(server)).toBe(2);
    });
    await screen.findByRole('button', { name: new RegExp(t('week.edit_shift', { range: '08:00–17:00' })) });
  });

  it('adds a shift on a day; offline it shows as pending', async () => {
    window.location.hash = '#/week/2026-12-06';
    const server = setup();
    await renderApp(server);
    await screen.findByText(formatAgorot(123_456), RAW);
    server.state.online = false;
    fireEvent.click(screen.getByRole('button', { name: t('week.add_on', { date: `${weekdayLong('2026-12-07')} ${formatDayMonth('2026-12-07')}` }) }));
    expect(screen.getByLabelText<HTMLInputElement>(t('shift_form.date')).value).toBe('2026-12-07');
    fireEvent.change(screen.getByLabelText(t('shift_form.start')), { target: { value: '7' } });
    fireEvent.change(screen.getByLabelText(t('shift_form.end')), { target: { value: '15' } });
    fireEvent.click(screen.getByRole('button', { name: t('shift_form.add') }));
    expect(await screen.findByText(t('week.pending'))).toBeTruthy();
  });

  it('moves to the next week', async () => {
    window.location.hash = '#/week/2026-12-06';
    const server = setup();
    await renderApp(server);
    await screen.findByText(formatAgorot(123_456), RAW);
    fireEvent.click(screen.getByRole('link', { name: t('common.next_week') }));
    await waitFor(() => {
      expect(totalsCalls(server, '/api/totals?from=2026-12-13&to=2026-12-19')).toBe(1);
    });
  });

  it('has no axe violations', async () => {
    window.location.hash = '#/week/2026-12-06';
    const server = setup();
    await renderApp(server);
    await screen.findByText(formatAgorot(123_456), RAW);
    vi.useRealTimers();
    const results = await axe.run(document.documentElement, { rules: { 'color-contrast': { enabled: false } } });
    expect(results.violations.map((v) => v.id)).toEqual([]);
  });
});
