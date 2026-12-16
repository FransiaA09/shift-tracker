import { cleanup, fireEvent, screen } from '@testing-library/react';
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
        weeks: [{ week_start: '2026-12-13', worked_minutes: 600, gross_agorot: 51_250 }],
      },
      { workplace_id: 2, worked_minutes: 480, regular_minutes: 480, overtime_minutes: [], gross_agorot: 40_000, weeks: [] },
    ],
    combined: {
      worked_minutes: 1080,
      gross_agorot: 91_250,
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
    expect(await screen.findByText(money(91_250))).toBeTruthy();
    expect(screen.getByText('18:00')).toBeTruthy();
    expect(screen.getByText(t('totals.unverified', { count: 1 }))).toBeTruthy();
    expect(screen.getByText(t('totals.params_version', { version: '2026.2' }))).toBeTruthy();
    expect(server.state.calls.map((c) => c.path)).toContain('/api/totals?month=2026-12');
  });

  it('switches to per-workplace and per-week views', async () => {
    const server = setup();
    await renderApp(server);
    await screen.findByText(money(91_250));
    fireEvent.click(screen.getByRole('button', { name: t('totals.view_workplace') }));
    expect(screen.getByText(t('totals.overtime', { rate: '125%' }))).toBeTruthy();
    expect(screen.getByText(money(40_000))).toBeTruthy();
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
    await screen.findByText(money(91_250));
    fireEvent.click(screen.getByRole('button', { name: t('common.previous_month') }));
    await screen.findByText(money(91_250));
    expect(server.state.calls.map((c) => c.path)).toContain('/api/totals?month=2026-11');
  });

  it('has no axe violations', async () => {
    const server = setup();
    await renderApp(server);
    await screen.findByText(money(91_250));
    vi.useRealTimers();
    const results = await axe.run(document.documentElement, { rules: { 'color-contrast': { enabled: false } } });
    expect(results.violations.map((v) => v.id)).toEqual([]);
  });
});
