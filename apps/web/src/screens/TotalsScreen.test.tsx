import { cleanup, fireEvent, screen, waitFor, within } from '@testing-library/react';
import axe from 'axe-core';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { t } from '../i18n';
import { formatAgorot } from '../lib/money';

/** Testing Library collapses whitespace in the DOM text (Intl uses a no-break space). */
const money = (agorot: number): string => formatAgorot(agorot).replace(/\s+/g, ' ');
import { formatShortDate } from '../lib/time';
import { createFakeServer, workplaceFixture } from '../test/fakeServer';
import { renderApp } from '../test/renderApp';
import { applyRootAttributes } from '../test/setupDocument';

function setup() {
  const server = createFakeServer();
  server.state.workplaces.push(workplaceFixture(), workplaceFixture({ id: 2, name: 'Beta' }));
  server.state.totals = {
    month: '2026-12',
    workplaces: [
      {
        workplace_id: 1,
        worked_minutes: 600,
        regular_minutes: 480,
        overtime_minutes: [
          { rate_bp: 12_500, minutes: 120 },
        ],
        gross_agorot: 51_250,
        bonus_agorot: 10_000,
        weeks: [{ week_start: '2026-12-13', worked_minutes: 600, gross_agorot: 51_250 }],
      },
      { workplace_id: 2, worked_minutes: 480, regular_minutes: 480, overtime_minutes: [], gross_agorot: 40_000, bonus_agorot: 0, weeks: [] },
    ],
    combined: {
      worked_minutes: 1080,
      gross_agorot: 91_250,
      bonus_agorot: 10_000,
      weeks: [{ week_start: '2026-12-06', worked_minutes: 480, gross_agorot: 40_000 }],
    },
    params_version: '2026.2',
    unverified_params: ['leave.c9'],
  };
  return server;
}

beforeEach(() => {
  applyRootAttributes(document);
  window.location.hash = '#/reports';
  localStorage.clear();
  vi.useFakeTimers({ shouldAdvanceTime: true, toFake: ['Date'] });
  vi.setSystemTime(new Date('2026-12-16T10:00:00Z'));
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
});

describe('totals', () => {
  it('shows the combined month exactly as the server returned it', async () => {
    const server = setup();
    await renderApp(server);
    // Big figure = wages + bonus (101,250); the lines below show wages and bonus apart.
    expect(await screen.findByText(money(101_250))).toBeTruthy();
    expect(screen.getByText(money(91_250))).toBeTruthy();
    expect(screen.getByText(t('totals.gross_wages'))).toBeTruthy();
    expect(screen.getByText(t('totals.bonus'))).toBeTruthy();
    expect(screen.getByText('18:00')).toBeTruthy();
    expect(screen.getByText(t('totals.unverified', { count: 1 }))).toBeTruthy();
    expect(screen.getByText(t('totals.params_version', { version: '2026.2' }))).toBeTruthy();
    expect(server.state.calls.map((c) => c.path)).toContain('/api/totals?month=2026-12');
  });

  it('switches to per-workplace and per-week views', async () => {
    const server = setup();
    await renderApp(server);
    await screen.findByText(money(101_250));
    fireEvent.click(screen.getByRole('button', { name: t('totals.view_workplace') }));
    expect(screen.getByText(t('totals.overtime', { rate: '125%' }))).toBeTruthy();
    // Per workplace: wages, bonus and their total (Alpha 512.50 + 100 = 612.50).
    const alpha = screen.getByRole('heading', { name: 'Alpha' }).closest('article');
    if (alpha === null) {
      throw new Error('card missing');
    }
    expect(within(alpha).getByText(money(51_250))).toBeTruthy();
    expect(within(alpha).getByText(money(10_000))).toBeTruthy();
    expect(within(alpha).getByText(money(61_250))).toBeTruthy();
    expect(screen.getAllByText(money(40_000))).toHaveLength(2);
    fireEvent.click(screen.getByRole('button', { name: t('totals.view_week') }));
    expect(screen.getByText(formatShortDate('2026-12-13'))).toBeTruthy();
    // Combined weeks come from the server, not summed in the browser (ADR-0004).
    expect(screen.getByText(t('totals.all_workplaces'))).toBeTruthy();
    expect(screen.getByText(formatShortDate('2026-12-06'))).toBeTruthy();
    expect(screen.getByRole('button', { name: t('totals.view_week') }).getAttribute('aria-pressed')).toBe('true');
  });

  it('loads the previous month', async () => {
    const server = setup();
    await renderApp(server);
    await screen.findByText(money(101_250));
    fireEvent.click(screen.getByRole('button', { name: t('common.previous_month') }));
    await screen.findByText(money(101_250));
    expect(server.state.calls.map((c) => c.path)).toContain('/api/totals?month=2026-11');
  });

  it('reloads the net estimate after a bonus change', async () => {
    const server = setup();
    await renderApp(server);
    await screen.findByText(money(101_250));
    const estimateCalls = (): number => server.state.calls.filter((c) => c.path === '/api/estimate?month=2026-12').length;
    expect(estimateCalls()).toBe(1);
    fireEvent.click(screen.getByRole('button', { name: t('bonuses.add') }));
    fireEvent.change(screen.getByLabelText(t('common.workplace')), { target: { value: '2' } });
    fireEvent.change(screen.getByLabelText(t('bonuses.amount')), { target: { value: '100' } });
    fireEvent.click(screen.getByRole('button', { name: t('common.save') }));
    await screen.findByText(t('bonuses.added'));
    await waitFor(() => {
      expect(estimateCalls()).toBe(2);
    });
  });

  it('adds, edits and deletes a bonus for the month and reloads the totals', async () => {
    const server = setup();
    await renderApp(server);
    await screen.findByText(money(101_250));
    expect(screen.getByText(t('bonuses.empty'))).toBeTruthy();
    const totalsCalls = (): number => server.state.calls.filter((c) => c.path === '/api/totals?month=2026-12').length;
    const before = totalsCalls();

    fireEvent.click(screen.getByRole('button', { name: t('bonuses.add') }));
    fireEvent.change(screen.getByLabelText(t('common.workplace')), { target: { value: '2' } });
    fireEvent.change(screen.getByLabelText(t('bonuses.amount')), { target: { value: '1,500.50' } });
    fireEvent.change(screen.getByLabelText(t('bonuses.paid_on')), { target: { value: '2026-12-10' } });
    fireEvent.change(screen.getByLabelText(t('bonuses.note')), { target: { value: 'holiday gift' } });
    fireEvent.click(screen.getByRole('button', { name: t('common.save') }));
    await screen.findByText(t('bonuses.added'));
    expect(server.state.bonuses).toEqual([
      { id: expect.any(Number) as number, workplace_id: 2, month: '2026-12', amount_agorot: 150_050, paid_on: '2026-12-10', note: 'holiday gift' },
    ]);
    await screen.findByText('holiday gift');
    await waitFor(() => {
      expect(totalsCalls()).toBeGreaterThan(before);
    });

    fireEvent.click(screen.getByRole('button', { name: t('bonuses.edit_label', { amount: formatAgorot(150_050) }) }));
    fireEvent.change(screen.getByLabelText(t('bonuses.amount')), { target: { value: '200' } });
    fireEvent.change(screen.getByLabelText(t('bonuses.paid_on')), { target: { value: '' } });
    fireEvent.click(screen.getByRole('button', { name: t('common.save') }));
    await screen.findByText(t('bonuses.saved'));
    expect(server.state.bonuses[0]).toMatchObject({ amount_agorot: 20_000, paid_on: null, workplace_id: 2 });

    fireEvent.click(await screen.findByRole('button', { name: t('bonuses.delete_label', { amount: formatAgorot(20_000) }) }));
    fireEvent.click(screen.getByRole('button', { name: t('bonuses.confirm_delete') }));
    await screen.findByText(t('bonuses.deleted'));
    expect(server.state.bonuses).toEqual([]);
    await screen.findByText(t('bonuses.empty'));
  });

  it('rejects a bonus paid outside the month or without an amount', async () => {
    const server = setup();
    await renderApp(server);
    await screen.findByText(money(101_250));
    fireEvent.click(screen.getByRole('button', { name: t('bonuses.add') }));
    fireEvent.click(screen.getByRole('button', { name: t('common.save') }));
    expect(screen.getByText(t('bonuses.error_amount'))).toBeTruthy();
    fireEvent.change(screen.getByLabelText(t('bonuses.amount')), { target: { value: '100' } });
    fireEvent.change(screen.getByLabelText(t('bonuses.paid_on')), { target: { value: '2027-01-02' } });
    fireEvent.click(screen.getByRole('button', { name: t('common.save') }));
    expect(screen.getByText(t('bonuses.error_paid_on'))).toBeTruthy();
    expect(server.state.calls.some((c) => c.path === '/api/bonuses' && c.method === 'POST')).toBe(false);
  });

  it('has no axe violations', async () => {
    const server = setup();
    await renderApp(server);
    await screen.findByText(money(101_250));
    vi.useRealTimers();
    const results = await axe.run(document.documentElement, { rules: { 'color-contrast': { enabled: false } } });
    expect(results.violations.map((v) => v.id)).toEqual([]);
  });
});
