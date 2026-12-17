import { act, cleanup, fireEvent, screen, waitFor } from '@testing-library/react';
import axe from 'axe-core';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { HOLD_MS } from '../components/HoldButton';
import { t } from '../i18n';
import { createFakeServer, workplaceFixture, type FakeServer } from '../test/fakeServer';
import { renderApp } from '../test/renderApp';
import { applyRootAttributes } from '../test/setupDocument';

function setup(): FakeServer {
  const server = createFakeServer();
  server.state.workplaces.push(workplaceFixture(), workplaceFixture({ id: 2, name: 'Beta', colour: '#c2410c' }));
  return server;
}

async function holdButton(name: string): Promise<HTMLElement> {
  return screen.findByRole('button', { name });
}

function hold(button: HTMLElement, ms: number): void {
  fireEvent.pointerDown(button, { button: 0, pointerId: 1 });
  act(() => {
    vi.advanceTimersByTime(ms);
  });
}

beforeEach(() => {
  applyRootAttributes(document);
  window.location.hash = '#/clock';
  localStorage.clear();
  vi.useFakeTimers({ shouldAdvanceTime: true });
  vi.setSystemTime(new Date('2026-12-16T06:00:00Z'));
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
});

describe('clock screen', () => {
  it('releasing before the hold time changes nothing', async () => {
    const server = setup();
    const { services } = await renderApp(server);
    const button = await holdButton(t('clock.hold_to_start'));
    hold(button, HOLD_MS - 100);
    fireEvent.pointerUp(button, { button: 0 });
    act(() => {
      vi.advanceTimersByTime(1000);
    });
    expect(services.outbox.getSnapshot().openShift).toBeNull();
    expect(services.outbox.getSnapshot().pending).toBe(0);
    expect(server.state.calls.some((c) => c.method === 'PUT')).toBe(false);
    expect(screen.getByRole('button', { name: t('clock.hold_to_start') })).toBeTruthy();
  });

  it('a pointer click (no hold) does nothing either', async () => {
    const server = setup();
    const { services } = await renderApp(server);
    fireEvent.click(await holdButton(t('clock.hold_to_start')), { detail: 1 });
    expect(services.outbox.getSnapshot().openShift).toBeNull();
    expect(screen.queryByText(t('clock.confirm_start'))).toBeNull();
  });

  it('start offline, stop online: one shift with the right duration', async () => {
    const server = setup();
    const { services } = await renderApp(server);
    const start = await holdButton(t('clock.hold_to_start'));
    server.state.online = false;
    hold(start, HOLD_MS);
    fireEvent.pointerUp(start);
    const stop = await holdButton(t('clock.hold_to_stop'));
    await screen.findByText(t('sync.pending', { count: 1 }), { exact: false });
    expect(services.outbox.getSnapshot().openShift?.workplace_id).toBe(1);

    // 8 h 30 min later, back online.
    act(() => {
      vi.advanceTimersByTime((8 * 60 + 30) * 60_000 - HOLD_MS);
    });
    server.state.online = true;
    hold(stop, HOLD_MS);
    await waitFor(() => {
      expect(services.outbox.getSnapshot().pending).toBe(0);
    });
    expect(server.state.shifts.size).toBe(1);
    const [stored] = [...server.state.shifts.values()];
    expect(stored).toMatchObject({ source: 'clock', workplace_id: 1 });
    const minutes = (Date.parse(stored?.end_utc ?? '') - Date.parse(stored?.start_utc ?? '')) / 60_000;
    expect(Math.round(minutes)).toBe(8 * 60 + 30);
    expect(await holdButton(t('clock.hold_to_start'))).toBeTruthy();
  });

  it('opens on the last used workplace and remembers a switch', async () => {
    localStorage.setItem('st.last_workplace', '2');
    const server = setup();
    await renderApp(server);
    const select = await screen.findByLabelText<HTMLSelectElement>(t('common.workplace'));
    expect(select.value).toBe('2');
    fireEvent.change(select, { target: { value: '1' } });
    expect(localStorage.getItem('st.last_workplace')).toBe('1');
  });

  it('a second open shift is refused (409) and the server shift is shown', async () => {
    const server = setup();
    const { services } = await renderApp(server);
    const start = await holdButton(t('clock.hold_to_start'));
    // Another device opened a shift after this screen loaded.
    server.state.shifts.set('other', {
      id: 'other',
      workplace_id: 2,
      start_utc: '2026-12-16T05:00:00Z',
      end_utc: null,
      break_minutes: 0,
      source: 'clock',
      note: null,
    });
    hold(start, HOLD_MS);
    await screen.findByText(t('sync.problem_open_shift'));
    expect(server.state.shifts.size).toBe(1);
    expect(services.outbox.getSnapshot().openShift).toBeNull();
  });

  it('adopts a shift already open on the server', async () => {
    const server = setup();
    server.state.shifts.set('open', {
      id: 'open',
      workplace_id: 2,
      start_utc: '2026-12-16T04:00:00Z',
      end_utc: null,
      break_minutes: 0,
      source: 'clock',
      note: null,
    });
    await renderApp(server);
    await holdButton(t('clock.hold_to_stop'));
    expect(screen.getByText(t('clock.running_at', { workplace: 'Beta' }))).toBeTruthy();
    expect(screen.getByText('2:00:00')).toBeTruthy();
  });

  it('warns when a shift passes 12 hours', async () => {
    const server = setup();
    server.state.shifts.set('long', {
      id: 'long',
      workplace_id: 1,
      start_utc: '2026-12-15T17:00:00Z',
      end_utc: null,
      break_minutes: 0,
      source: 'clock',
      note: null,
    });
    await renderApp(server);
    expect(await screen.findByText(t('clock.twelve_hour_warning'))).toBeTruthy();
  });

  it('keyboard and screen-reader users confirm instead of holding', async () => {
    const server = setup();
    const { services } = await renderApp(server);
    fireEvent.click(await holdButton(t('clock.hold_to_start')));
    expect(screen.getByText(t('clock.confirm_start'))).toBeTruthy();
    fireEvent.click(screen.getByRole('button', { name: t('common.cancel') }));
    expect(services.outbox.getSnapshot().openShift).toBeNull();
    fireEvent.click(screen.getByRole('button', { name: t('clock.hold_to_start') }));
    fireEvent.click(screen.getByRole('button', { name: t('common.confirm') }));
    await holdButton(t('clock.hold_to_stop'));
    await waitFor(() => {
      expect(server.state.shifts.size).toBe(1);
    });
  });

  it('the keyboard confirm step returns focus to the clock button (Escape cancels)', async () => {
    const server = setup();
    const { services } = await renderApp(server);
    const button = await holdButton(t('clock.hold_to_start'));
    fireEvent.click(button);
    expect(document.activeElement).toBe(screen.getByRole('button', { name: t('common.confirm') }));
    fireEvent.keyDown(document.activeElement ?? document.body, { key: 'Escape' });
    expect(screen.queryByText(t('clock.confirm_start'))).toBeNull();
    expect(document.activeElement).toBe(button);
    fireEvent.click(button);
    fireEvent.click(screen.getByRole('button', { name: t('common.confirm') }));
    expect(document.activeElement).toBe(button);
    await holdButton(t('clock.hold_to_stop'));
    expect(services.outbox.getSnapshot().openShift).not.toBeNull();
    expect(screen.getByText(t('clock.elapsed_label'), { exact: false }).className).toBe('visually-hidden');
  });

  it('records break minutes on stop', async () => {
    const server = setup();
    const { services } = await renderApp(server);
    hold(await holdButton(t('clock.hold_to_start')), HOLD_MS);
    const stop = await holdButton(t('clock.hold_to_stop'));
    fireEvent.change(screen.getByLabelText(t('clock.break_label')), { target: { value: '30' } });
    hold(stop, HOLD_MS);
    await waitFor(() => {
      expect(services.outbox.getSnapshot().openShift).toBeNull();
    });
    await waitFor(() => {
      expect([...server.state.shifts.values()][0]?.break_minutes).toBe(30);
    });
  });

  it('has no axe violations with a running shift', async () => {
    const server = setup();
    await renderApp(server);
    hold(await holdButton(t('clock.hold_to_start')), HOLD_MS);
    await holdButton(t('clock.hold_to_stop'));
    vi.useRealTimers();
    const results = await axe.run(document.documentElement, { rules: { 'color-contrast': { enabled: false } } });
    expect(results.violations.map((v) => v.id)).toEqual([]);
  });
});
