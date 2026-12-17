import { cleanup, fireEvent, screen, waitFor, within } from '@testing-library/react';
import axe from 'axe-core';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { filenameFrom } from '../api/client';
import type { EstimateYear, MonthTotals } from '../api/types';
import { t } from '../i18n';
import { formatAgorot } from '../lib/money';
import { formatMonthTitle } from '../lib/time';
import { createFakeServer, workplaceFixture } from '../test/fakeServer';
import { renderApp } from '../test/renderApp';
import { applyRootAttributes } from '../test/setupDocument';
import { reportMonths } from './YearReport';

/** Testing Library collapses whitespace in the DOM text (Intl uses a no-break space). */
const money = (agorot: number): string => formatAgorot(agorot).replace(/\s+/g, ' ');

/** Fixture figures are arbitrary: the UI must show them as given (no maths in the browser). */
const monthTotals: MonthTotals = {
  month: '2026-12',
  workplaces: [],
  combined: { worked_minutes: 600, gross_agorot: 51_250, bonus_agorot: 10_000, weeks: [] },
  params_version: '2026.2',
  unverified_params: [],
};

const yearEstimate: EstimateYear = {
  year: 2026,
  credit_points_hundredths: 600,
  missing_inputs: [],
  months: [
    { month: '2026-11', gross: 900_001, taxable_income: 900_001, income_tax: 50_000, national_insurance: 30_000, health_tax: 31_000, total_deductions: 111_002, net: 789_003 },
    { month: '2026-12', gross: 1_000_004, taxable_income: 1_000_004, income_tax: 61_100, national_insurance: 32_200, health_tax: 33_300, total_deductions: 126_605, net: 873_406 },
  ],
  annual_estimate: {
    months: 2,
    liability: { period: 'annual', taxable_income: 1_900_000, estimated_tax: 100_007, credit_points: 600 },
    withheld: 111_108,
    difference: -11_109,
    outcome: 'expected_refund',
    unverified_params: [],
  },
  params_version: '2026.2',
  unverified_params: [],
};

function setup() {
  const server = createFakeServer();
  server.state.workplaces.push(workplaceFixture(), workplaceFixture({ id: 2, name: 'Beta' }));
  server.state.totals = monthTotals;
  server.state.rangeTotals = {
    workplaces: [
      { workplace_id: 2, worked_minutes: 7_230, regular_minutes: 7_230, overtime_minutes: [], gross_agorot: 777_701, bonus_agorot: 5_002, weeks: [] },
    ],
    combined: { worked_minutes: 9_999, gross_agorot: 888_803, bonus_agorot: 66_604, weeks: [] },
    params_version: '2026.2',
    unverified_params: [],
  };
  server.state.estimateYear = yearEstimate;
  return server;
}

const monthsTable = async (): Promise<HTMLElement> => {
  const heading = await screen.findByRole('heading', { name: t('year.months_title', { year: 2026 }) });
  const card = heading.closest('article');
  if (card === null) {
    throw new Error('months card missing');
  }
  await within(card).findByRole('table');
  return card;
};

beforeEach(() => {
  applyRootAttributes(document);
  window.location.hash = '#/reports/2026';
  localStorage.clear();
  vi.useFakeTimers({ shouldAdvanceTime: true, toFake: ['Date'] });
  vi.setSystemTime(new Date('2026-12-16T10:00:00Z'));
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
  vi.restoreAllMocks();
});

describe('yearly view', () => {
  it('lists the months to date of the current year and all twelve of a past one', () => {
    expect(reportMonths(2026, '2026-03')).toEqual(['2026-01', '2026-02', '2026-03']);
    expect(reportMonths(2025, '2026-03')).toHaveLength(12);
  });

  it('shows months, workplace totals and the annual refund exactly as the server returned them', async () => {
    const server = setup();
    server.state.taxProfiles.set(2026, 600);
    await renderApp(server);
    const card = await monthsTable();
    const rows = within(card).getAllByRole('row');
    // Header, twelve months (December is the current month), the year line.
    expect(rows).toHaveLength(14);
    const nov = within(card).getByRole('link', { name: formatMonthTitle('2026-11') });
    expect(nov.getAttribute('href')).toBe('#/reports/2026-11');
    const novRow = nov.closest('tr');
    if (novRow === null) {
      throw new Error('row missing');
    }
    for (const v of [51_250, 10_000, 900_001, 111_002, 789_003]) {
      expect(within(novRow).getByText(money(v)).tagName).toBe('BDI');
    }
    // A month without an estimate line shows a dash, not a computed figure.
    const janRow = within(card).getByRole('link', { name: formatMonthTitle('2026-01') }).closest('tr');
    expect(janRow?.querySelectorAll('.visually-hidden')).toHaveLength(3);
    // Year line from the server's yearly totals.
    expect(within(card).getByText(money(888_803))).toBeTruthy();
    expect(within(card).getByText(money(66_604))).toBeTruthy();

    const wpCard = screen.getByRole('heading', { name: t('year.workplaces_title') }).closest('article');
    if (wpCard === null) {
      throw new Error('workplaces card missing');
    }
    expect(within(wpCard).getByText('Beta')).toBeTruthy();
    expect(within(wpCard).getByText(money(777_701))).toBeTruthy();

    expect(screen.getByText(t('estimate.year_refund'))).toBeTruthy();
    expect(screen.getByText(money(11_109))).toBeTruthy();
    expect(screen.getByText(money(100_007))).toBeTruthy();
    expect(screen.queryByText(t('estimate.year_balance_due'))).toBeNull();
    expect(screen.getAllByText(t('estimate.notice')).length).toBeGreaterThan(0);

    const paths = server.state.calls.map((c) => c.path);
    expect(paths).toContain('/api/estimate/year?year=2026');
    expect(paths).toContain('/api/totals?from=2026-01-01&to=2026-12-31');
    expect(paths).toContain('/api/totals?month=2026-01');
    expect(paths).toContain('/api/totals?month=2026-12');
  });

  it('asks for credit points and shows no deduction or net figure without them', async () => {
    const server = setup();
    await renderApp(server);
    const card = await monthsTable();
    expect(within(card).getByText(t('estimate.missing_credit_points', { year: 2026 }))).toBeTruthy();
    expect(within(card).queryByText(money(789_003))).toBeNull();
    expect(screen.queryByText(t('estimate.year_refund'))).toBeNull();
  });

  it('opens a month from its row and switches back to the year', async () => {
    const server = setup();
    await renderApp(server);
    const card = await monthsTable();
    window.location.hash = within(card).getByRole('link', { name: formatMonthTitle('2026-11') }).getAttribute('href') ?? '';
    fireEvent(window, new HashChangeEvent('hashchange'));
    expect(await screen.findByRole('heading', { name: formatMonthTitle('2026-11') })).toBeTruthy();
    await waitFor(() => {
      expect(server.state.calls.map((c) => c.path)).toContain('/api/estimate?month=2026-11');
    });
    fireEvent.click(screen.getByRole('button', { name: t('year.period_year') }));
    expect(window.location.hash).toBe('#/reports/2026');
  });

  it('caps the year picker at the current year', async () => {
    const server = setup();
    await renderApp(server);
    await monthsTable();
    expect(screen.getByRole<HTMLButtonElement>('button', { name: t('year.next') }).disabled).toBe(true);
    fireEvent.click(screen.getByRole('button', { name: t('year.previous') }));
    expect(window.location.hash).toBe('#/reports/2025');
  });

  it('downloads the JSON export with the session cookie and the server file name', async () => {
    const server = setup();
    const created = vi.fn(() => 'blob:test');
    URL.createObjectURL = created;
    URL.revokeObjectURL = vi.fn();
    const clicks: HTMLAnchorElement[] = [];
    vi.spyOn(HTMLAnchorElement.prototype, 'click').mockImplementation(function (this: HTMLAnchorElement) {
      clicks.push(this);
    });
    await renderApp(server);
    await monthsTable();
    fireEvent.click(screen.getByRole('button', { name: t('export.json') }));
    await waitFor(() => {
      expect(clicks).toHaveLength(1);
    });
    expect(clicks[0]?.download).toBe('export.json');
    expect(created).toHaveBeenCalledTimes(1);
    expect(server.state.calls.map((c) => c.path)).toContain('/api/export?format=json');
  });

  it('shows a Hebrew error when the export endpoint is missing', async () => {
    const server = setup();
    const original = server.fetch;
    server.fetch = (input, init) =>
      input.startsWith('/api/export') ? Promise.resolve(new Response('{"error":"not_found"}', { status: 404 })) : original(input, init);
    await renderApp(server);
    await monthsTable();
    fireEvent.click(screen.getByRole('button', { name: t('export.csv') }));
    expect(await screen.findByRole('alert')).toBeTruthy();
    expect(screen.getByRole('alert').textContent).toBe(t('errors.not_found'));
  });

  it('offers the monthly PDF on the month view', async () => {
    const server = setup();
    URL.createObjectURL = vi.fn(() => 'blob:test');
    URL.revokeObjectURL = vi.fn();
    const clicks: HTMLAnchorElement[] = [];
    vi.spyOn(HTMLAnchorElement.prototype, 'click').mockImplementation(function (this: HTMLAnchorElement) {
      clicks.push(this);
    });
    window.location.hash = '#/reports/2026-10';
    await renderApp(server);
    fireEvent.click(await screen.findByRole('button', { name: t('export.month_pdf') }));
    await waitFor(() => {
      expect(clicks[0]?.download).toBe('month-2026-10.pdf');
    });
    expect(server.state.calls.map((c) => c.path)).toContain('/api/months/2026-10/pdf');
  });

  it('reads only a plain file name from Content-Disposition', () => {
    expect(filenameFrom('attachment; filename="a.csv"')).toBe('a.csv');
    expect(filenameFrom('attachment; filename=../../x.json')).toBe('x.json');
    expect(filenameFrom(null)).toBeNull();
  });

  it('has no axe violations', async () => {
    const server = setup();
    server.state.taxProfiles.set(2026, 600);
    await renderApp(server);
    await monthsTable();
    const results = await axe.run(document.documentElement, { rules: { 'color-contrast': { enabled: false } } });
    expect(results.violations.map((v) => v.id)).toEqual([]);
  });
});
