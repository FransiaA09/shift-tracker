import { cleanup, fireEvent, screen, waitFor } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import { t } from '../i18n';
import { formatShortDate } from '../lib/time';
import { createFakeServer, workplaceFixture } from '../test/fakeServer';
import { renderApp } from '../test/renderApp';
import { applyRootAttributes } from '../test/setupDocument';

beforeEach(() => {
  applyRootAttributes(document);
  window.location.hash = '#/entry';
  localStorage.clear();
});

afterEach(() => {
  cleanup();
});

function formOf(element: HTMLElement): HTMLFormElement {
  const form = element.closest('form');
  if (form === null) {
    throw new Error('no form');
  }
  return form;
}

function fill(label: string, value: string): void {
  fireEvent.change(screen.getByLabelText(label), { target: { value } });
}

describe('manual entry and back-fill', () => {
  it('enters several past shifts without leaving the form; totals refresh after each save', async () => {
    const server = createFakeServer();
    server.state.workplaces.push(workplaceFixture());
    await renderApp(server);
    await screen.findByLabelText(t('shift_form.date'));

    fill(t('shift_form.date'), '2026-11-01');
    fill(t('shift_form.start'), '08:00');
    fill(t('shift_form.end'), '16:30');
    fill(t('shift_form.break'), '30');
    expect(screen.getByText(t('shift_form.duration', { duration: '8:00' }))).toBeTruthy();
    fireEvent.submit(formOf(screen.getByLabelText(t('shift_form.date'))));
    await screen.findByText(t('shift_form.saved', { date: formatShortDate('2026-11-01'), start: '08:00', end: '16:30' }));

    // Still in the form, on the next day, same hours; focus is back on the date.
    const date = screen.getByLabelText<HTMLInputElement>(t('shift_form.date'));
    expect(date.value).toBe('2026-11-02');
    expect(document.activeElement).toBe(date);
    expect(screen.getByLabelText<HTMLInputElement>(t('shift_form.start')).value).toBe('08:00');

    // A night shift: the end time before the start time means the next morning.
    fill(t('shift_form.start'), '22:00');
    fill(t('shift_form.end'), '06:00');
    fill(t('shift_form.break'), '0');
    fireEvent.submit(formOf(date));
    await waitFor(() => {
      expect(server.state.shifts.size).toBe(2);
    });
    const shifts = [...server.state.shifts.values()];
    expect(shifts[0]).toMatchObject({ start_utc: '2026-11-01T06:00:00Z', end_utc: '2026-11-01T14:30:00Z', break_minutes: 30, source: 'manual' });
    expect(shifts[1]).toMatchObject({ start_utc: '2026-11-02T20:00:00Z', end_utc: '2026-11-03T04:00:00Z' });
    await waitFor(() => {
      expect(server.state.calls.filter((c) => c.path === '/api/totals?month=2026-11').length).toBeGreaterThanOrEqual(2);
    });
  });

  it('saves on the device when the server is down', async () => {
    const server = createFakeServer();
    server.state.workplaces.push(workplaceFixture());
    const { services } = await renderApp(server);
    await screen.findByLabelText(t('shift_form.date'));
    server.state.online = false;
    fill(t('shift_form.date'), '2026-10-05');
    fill(t('shift_form.start'), '09:00');
    fill(t('shift_form.end'), '17:00');
    fireEvent.submit(formOf(screen.getByLabelText(t('shift_form.date'))));
    await screen.findByText(t('shift_form.queued', { date: formatShortDate('2026-10-05'), start: '09:00', end: '17:00' }));
    expect(services.outbox.getSnapshot().pending).toBe(1);
  });

  it('validates required fields and a break longer than the shift', async () => {
    const server = createFakeServer();
    server.state.workplaces.push(workplaceFixture());
    await renderApp(server);
    await screen.findByLabelText(t('shift_form.date'));
    const form = formOf(screen.getByLabelText(t('shift_form.date')));
    fireEvent.submit(form);
    expect(screen.getByText(t('shift_form.error_required'))).toBeTruthy();
    fill(t('shift_form.start'), '08:00');
    fill(t('shift_form.end'), '09:00');
    fill(t('shift_form.break'), '60');
    fireEvent.submit(form);
    expect(screen.getByText(t('shift_form.error_break_too_long'))).toBeTruthy();
    expect(server.state.calls.some((c) => c.method === 'PUT')).toBe(false);
  });

  it('types times as digits: "8" and "1630", normalised on blur and on submit; arrows step 15 minutes', async () => {
    const server = createFakeServer();
    server.state.workplaces.push(workplaceFixture());
    await renderApp(server);
    const start = await screen.findByLabelText<HTMLInputElement>(t('shift_form.start'));
    const end = screen.getByLabelText<HTMLInputElement>(t('shift_form.end'));
    expect(start.type).toBe('text');
    expect(start.inputMode).toBe('numeric');
    expect(start.getAttribute('dir')).toBe('ltr');
    fill(t('shift_form.date'), '2026-11-04');
    fill(t('shift_form.start'), '8');
    fireEvent.blur(start);
    expect(start.value).toBe('08:00');
    fireEvent.keyDown(start, { key: 'ArrowUp' });
    expect(start.value).toBe('08:15');
    fireEvent.keyDown(start, { key: 'ArrowDown' });
    expect(start.value).toBe('08:00');
    // Submitted straight from the keyboard, without leaving the field first.
    fill(t('shift_form.end'), '1630');
    fireEvent.submit(formOf(end));
    await screen.findByText(t('shift_form.saved', { date: formatShortDate('2026-11-04'), start: '08:00', end: '16:30' }));
    expect([...server.state.shifts.values()][0]).toMatchObject({ start_utc: '2026-11-04T06:00:00Z', end_utc: '2026-11-04T14:30:00Z' });
  });

  it('flags a time it cannot read', async () => {
    const server = createFakeServer();
    server.state.workplaces.push(workplaceFixture());
    await renderApp(server);
    const start = await screen.findByLabelText<HTMLInputElement>(t('shift_form.start'));
    fill(t('shift_form.start'), '2560');
    fireEvent.blur(start);
    expect(screen.getByText(t('time_field.invalid'))).toBeTruthy();
    expect(start.getAttribute('aria-invalid')).toBe('true');
    fill(t('shift_form.end'), '17');
    fireEvent.submit(formOf(start));
    expect(screen.getByText(t('shift_form.error_invalid_time'))).toBeTruthy();
    expect(server.state.calls.some((c) => c.method === 'PUT')).toBe(false);
  });
});
