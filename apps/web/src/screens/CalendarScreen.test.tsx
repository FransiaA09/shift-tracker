import { cleanup, fireEvent, screen, waitFor, within } from '@testing-library/react';
import axe from 'axe-core';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { t } from '../i18n';
import { formatLongDate, formatMonthTitle, hebrewDate } from '../lib/time';
import { createFakeServer, workplaceFixture } from '../test/fakeServer';
import { renderApp } from '../test/renderApp';
import { applyRootAttributes } from '../test/setupDocument';

const HOLIDAY = String.fromCodePoint(0x5d7, 0x5e0, 0x5d5, 0x5db, 0x5d4);

function setup() {
  const server = createFakeServer();
  server.state.workplaces.push(workplaceFixture(), workplaceFixture({ id: 2, name: 'Beta', colour: '#c2410c' }));
  server.state.holidays.push({ date: '2026-12-05', key: 'hanukkah', name_he: HOLIDAY, kind: 'observance' });
  server.state.shifts.set('s1', {
    id: 's1',
    workplace_id: 2,
    start_utc: '2026-12-10T06:00:00Z',
    end_utc: '2026-12-10T14:00:00Z',
    break_minutes: 0,
    source: 'manual',
    note: null,
    updated_at: 'x',
  });
  return server;
}

function dayButton(date: string): HTMLElement {
  return screen.getByRole('button', { name: new RegExp(`^${formatLongDate(date)}`) });
}

beforeEach(() => {
  applyRootAttributes(document);
  window.location.hash = '#/calendar';
  localStorage.clear();
  vi.useFakeTimers({ shouldAdvanceTime: true, toFake: ['Date'] });
  vi.setSystemTime(new Date('2026-12-16T10:00:00Z'));
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
});

describe('month calendar', () => {
  it('shows a Sunday-first month with Hebrew dates, holidays and workplace colours', async () => {
    const server = setup();
    await renderApp(server);
    await screen.findByText(HOLIDAY);
    const grid = screen.getByRole('list', { name: formatMonthTitle('2026-12') });
    const cells = within(grid).getAllByRole('button');
    expect(cells).toHaveLength(35);
    expect(cells[0]?.getAttribute('aria-label')).toContain(formatLongDate('2026-11-29'));
    expect(within(dayButton('2026-12-16')).getByText(hebrewDate('2026-12-16'))).toBeTruthy();
    expect(dayButton('2026-12-16').getAttribute('aria-current')).toBe('date');
    expect(dayButton('2026-12-05').getAttribute('aria-label')).toContain(HOLIDAY);
    const bar = dayButton('2026-12-10').querySelector<HTMLElement>('.chip-bar');
    expect(bar?.style.backgroundColor).toBe('rgb(194, 65, 12)');
    expect(server.state.calls.map((c) => c.path)).toContain('/api/shifts?from=2026-11-29&to=2027-01-02');
    expect(server.state.calls.map((c) => c.path)).toContain('/api/holidays?year=2027');
  });

  it('tap a day to add a shift', async () => {
    const server = setup();
    await renderApp(server);
    await screen.findByText(HOLIDAY);
    fireEvent.click(dayButton('2026-12-14'));
    expect(screen.getByText(t('calendar.no_shifts'))).toBeTruthy();
    fireEvent.click(screen.getByRole('button', { name: t('calendar.add_shift') }));
    expect(screen.getByLabelText<HTMLInputElement>(t('shift_form.date')).value).toBe('2026-12-14');
    fireEvent.change(screen.getByLabelText(t('shift_form.start')), { target: { value: '07:00' } });
    fireEvent.change(screen.getByLabelText(t('shift_form.end')), { target: { value: '15:00' } });
    fireEvent.click(screen.getByRole('button', { name: t('shift_form.add') }));
    await waitFor(() => {
      expect(server.state.shifts.size).toBe(2);
    });
    await waitFor(() => {
      expect(dayButton('2026-12-14').querySelectorAll('.chip-bar')).toHaveLength(1);
    });
  });

  it('tap a day to edit and then delete a shift', async () => {
    const server = setup();
    await renderApp(server);
    await screen.findByText(HOLIDAY);
    fireEvent.click(dayButton('2026-12-10'));
    fireEvent.click(screen.getByRole('button', { name: t('calendar.edit_shift', { range: '08:00–16:00' }) }));
    fireEvent.change(screen.getByLabelText(t('shift_form.end')), { target: { value: '17:00' } });
    fireEvent.click(screen.getByRole('button', { name: t('common.save') }));
    await waitFor(() => {
      expect(server.state.shifts.get('s1')?.end_utc).toBe('2026-12-10T15:00:00Z');
    });

    fireEvent.click(await screen.findByRole('button', { name: t('calendar.edit_shift', { range: '08:00–17:00' }) }));
    fireEvent.click(screen.getByRole('button', { name: t('common.delete') }));
    fireEvent.click(screen.getByRole('button', { name: t('shift_form.confirm_delete') }));
    await waitFor(() => {
      expect(server.state.deleted.has('s1')).toBe(true);
    });
    await screen.findByText(t('calendar.no_shifts'));
  });

  it('moves between months', async () => {
    const server = setup();
    await renderApp(server);
    await screen.findByText(HOLIDAY);
    fireEvent.click(screen.getByRole('button', { name: t('common.next_month') }));
    await waitFor(() => {
      expect(server.state.calls.map((c) => c.path)).toContain('/api/shifts?from=2026-12-27&to=2027-02-06');
    });
  });

  it('marks a day as vacation, edits it to sick and removes it, without touching shifts', async () => {
    const server = setup();
    await renderApp(server);
    await screen.findByText(HOLIDAY);
    fireEvent.click(dayButton('2026-12-10'));
    fireEvent.click(screen.getByRole('button', { name: t('day_marks.add_vacation') }));
    fireEvent.change(screen.getByLabelText(t('day_marks.workplace_optional')), { target: { value: '2' } });
    fireEvent.change(screen.getByLabelText(t('day_marks.note')), { target: { value: ' trip ' } });
    fireEvent.click(screen.getByRole('button', { name: t('common.save') }));
    await waitFor(() => {
      expect(server.state.dayMarks).toEqual([{ id: expect.any(Number) as number, date: '2026-12-10', kind: 'vacation', workplace_id: 2, note: 'trip' }]);
    });
    await waitFor(() => {
      expect(within(dayButton('2026-12-10')).getByText(t('day_marks.kind_vacation'))).toBeTruthy();
    });
    expect(dayButton('2026-12-10').getAttribute('aria-label')).toContain(t('day_marks.kind_vacation'));

    fireEvent.click(screen.getByRole('button', { name: t('day_marks.edit_label', { kind: t('day_marks.kind_vacation') }) }));
    fireEvent.change(screen.getByLabelText(t('day_marks.kind')), { target: { value: 'sick' } });
    fireEvent.click(screen.getByRole('button', { name: t('common.save') }));
    await waitFor(() => {
      expect(server.state.dayMarks[0]?.kind).toBe('sick');
    });

    fireEvent.click(await screen.findByRole('button', { name: t('day_marks.delete_label', { kind: t('day_marks.kind_sick') }) }));
    fireEvent.click(screen.getByRole('button', { name: t('day_marks.confirm_delete') }));
    await waitFor(() => {
      expect(server.state.dayMarks).toEqual([]);
    });
    expect(server.state.shifts.has('s1')).toBe(true);
    expect(server.state.calls.some((c) => c.path.startsWith('/api/shifts/'))).toBe(false);
  });

  it('keyboard focus moves into the day-mark form and back to the section title when it closes', async () => {
    const server = setup();
    await renderApp(server);
    await screen.findByText(HOLIDAY);
    fireEvent.click(dayButton('2026-12-10'));
    const add = screen.getByRole('button', { name: t('day_marks.add_vacation') });
    add.focus();
    fireEvent.keyDown(add, { key: 'Enter' });
    fireEvent.click(add);
    expect(document.activeElement).toBe(screen.getByLabelText(t('day_marks.kind')));
    fireEvent.click(screen.getByRole('button', { name: t('common.cancel') }));
    await waitFor(() => {
      expect(document.activeElement).toBe(screen.getByRole('heading', { name: t('day_marks.title') }));
    });
  });

  it('shows an existing sick mark on the calendar', async () => {
    const server = setup();
    server.state.dayMarks.push({ id: 99, date: '2026-12-03', kind: 'sick', workplace_id: null, note: null });
    await renderApp(server);
    await screen.findByText(HOLIDAY);
    expect(within(dayButton('2026-12-03')).getByText(t('day_marks.kind_sick'))).toBeTruthy();
    expect(server.state.calls.map((c) => c.path)).toContain('/api/day-marks?from=2026-11-29&to=2027-01-02');
  });

  it('has no axe violations with a day open', async () => {
    const server = setup();
    await renderApp(server);
    await screen.findByText(HOLIDAY);
    fireEvent.click(dayButton('2026-12-10'));
    vi.useRealTimers();
    const results = await axe.run(document.documentElement, { rules: { 'color-contrast': { enabled: false } } });
    expect(results.violations.map((v) => v.id)).toEqual([]);
  });
});
