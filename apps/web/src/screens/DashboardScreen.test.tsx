import { cleanup, fireEvent, screen, within } from '@testing-library/react';
import axe from 'axe-core';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { EstimateMonth, MonthEstimate } from '../api/types';
import { t } from '../i18n';
import { formatAgorot } from '../lib/money';
import { formatMonthTitle } from '../lib/time';
import { createFakeServer, workplaceFixture } from '../test/fakeServer';
import { renderApp } from '../test/renderApp';
import { applyRootAttributes } from '../test/setupDocument';

/** Testing Library collapses whitespace in the DOM text (Intl uses a no-break space). */
const money = (agorot: number): string => formatAgorot(agorot).replace(/\s+/g, ' ');

function monthEstimate(gross: number, net: number): MonthEstimate {
  return {
    model: 'combined',
    workplaces: [],
    gross,
    taxable_income: gross,
    income_tax: 0,
    national_insurance: 0,
    health_tax: 0,
    total_deductions: gross - net,
    net,
    combined: null,
    unverified_params: [],
  };
}

function setup({ creditPoints }: { creditPoints: boolean }) {
  const server = createFakeServer();
  server.state.workplaces.push(workplaceFixture(), workplaceFixture({ id: 2, name: 'Beta', colour: '#c2410c' }));
  if (creditPoints) {
    server.state.taxProfiles.set(2026, 225);
  }
  server.state.totals = {
    month: '2026-12',
    workplaces: [
      { workplace_id: 1, worked_minutes: 600, regular_minutes: 600, overtime_minutes: [], gross_agorot: 50_000, bonus_agorot: 10_000, weeks: [] },
      { workplace_id: 2, worked_minutes: 90, regular_minutes: 90, overtime_minutes: [], gross_agorot: 7_500, bonus_agorot: 0, weeks: [] },
    ],
    combined: { worked_minutes: 690, gross_agorot: 57_500, bonus_agorot: 10_000, weeks: [] },
    params_version: '2026.2',
    unverified_params: [],
  };
  server.state.rangeTotals = {
    workplaces: [{ workplace_id: 2, worked_minutes: 270, regular_minutes: 270, overtime_minutes: [], gross_agorot: 13_500, weeks: [] }],
    combined: { worked_minutes: 270, gross_agorot: 13_500, weeks: [] },
    params_version: '2026.2',
    unverified_params: [],
  };
  const estimate: EstimateMonth = {
    month: '2026-12',
    tax_year: 2026,
    credit_points_hundredths: 225,
    missing_inputs: [],
    inputs: [],
    combined_estimate: monthEstimate(70_000, 61_234),
    per_employer_estimate: null,
    per_employer_setup: null,
    params_version: '2026.2',
    unverified_params: [],
  };
  server.state.estimate = estimate;
  server.state.estimateYear = {
    year: 2026,
    credit_points_hundredths: 225,
    missing_inputs: [],
    months: [
      { month: '2026-11', gross: 900_000, taxable_income: 900_000, income_tax: 50_000, national_insurance: 0, health_tax: 0, total_deductions: 100_000, net: 800_000 },
      { month: '2026-12', gross: 70_000, taxable_income: 70_000, income_tax: 0, national_insurance: 0, health_tax: 0, total_deductions: 8_766, net: 61_234 },
    ],
    annual_estimate: null,
    params_version: '2026.2',
    unverified_params: [],
  };
  return server;
}

beforeEach(() => {
  applyRootAttributes(document);
  window.location.hash = '#/home';
  localStorage.clear();
  vi.useFakeTimers({ shouldAdvanceTime: true, toFake: ['Date'] });
  vi.setSystemTime(new Date('2026-12-16T10:00:00Z'));
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
});

describe('home dashboard', () => {
  it('shows this month before and after tax exactly as the server returned them, labelled estimate', async () => {
    const server = setup({ creditPoints: true });
    await renderApp(server);
    expect((await screen.findAllByText(money(70_000))).length).toBeGreaterThan(0);
    const net = screen.getAllByText(money(61_234))[0];
    expect(net).toBeTruthy();
    expect(screen.getByText(t('dashboard.after_tax'))).toBeTruthy();
    expect(screen.getByText(t('dashboard.net_note'))).toBeTruthy();
    const paths = server.state.calls.map((c) => c.path);
    expect(paths).toContain('/api/totals?month=2026-12');
    expect(paths).toContain('/api/estimate?month=2026-12');
    // Week of Wednesday 2026-12-16 runs Sunday 13 to Saturday 19.
    expect(paths).toContain('/api/totals?from=2026-12-13&to=2026-12-19');
    expect(paths).toContain('/api/estimate/year?year=2026');
  });

  it('shows hours per workplace for the week and the month with their names', async () => {
    await renderApp(setup({ creditPoints: true }));
    const week = await screen.findByRole('list', { name: t('dashboard.hours_week') });
    expect(within(week).getByText('Beta')).toBeTruthy();
    expect(within(week).getByText('4:30')).toBeTruthy();
    expect(within(week).queryByText('Alpha')).toBeNull();
    const month = await screen.findByRole('list', { name: t('dashboard.hours_month') });
    expect(within(month).getByText('Alpha')).toBeTruthy();
    expect(within(month).getByText('10:00')).toBeTruthy();
    expect(within(month).getByText('1:30')).toBeTruthy();
  });

  it('without credit points shows the gross from totals and the short message with a link', async () => {
    await renderApp(setup({ creditPoints: false }));
    // Wages + bonus from the totals (57,500 + 10,000).
    expect(await screen.findByText(money(67_500))).toBeTruthy();
    expect(screen.getByText(t('dashboard.gross_wages_bonus'))).toBeTruthy();
    expect(screen.getAllByText(t('estimate.missing_credit_points', { year: 2026 })).length).toBe(2);
    const links = screen.getAllByRole('link', { name: t('estimate.missing_link') });
    expect(links[0]?.getAttribute('href')).toBe('#/settings');
  });

  it('draws the year chart with January on the left and reads a month on focus', async () => {
    const { container } = await renderApp(setup({ creditPoints: true }));
    const nov = await screen.findByRole('img', {
      name: t('dashboard.chart_month_label', { month: formatMonthTitle('2026-11'), gross: formatAgorot(900_000), net: formatAgorot(800_000) }),
    });
    const dec = screen.getByRole('img', {
      name: t('dashboard.chart_month_label', { month: formatMonthTitle('2026-12'), gross: formatAgorot(70_000), net: formatAgorot(61_234) }),
    });
    const x = (g: Element) => Number(g.querySelector('.chart-bar-gross')?.getAttribute('x'));
    expect(x(nov)).toBeLessThan(x(dec));
    // Taller bar for the larger month.
    const h = (g: Element) => Number(g.querySelector('.chart-bar-gross')?.getAttribute('height'));
    expect(h(nov)).toBeGreaterThan(h(dec));
    fireEvent.focus(nov);
    const readout = container.querySelector('.chart-readout');
    expect(readout?.textContent).toContain(formatMonthTitle('2026-11'));
    expect(within(readout as HTMLElement).getByText(money(800_000))).toBeTruthy();
    // Months without data are not keyboard stops.
    expect(container.querySelectorAll('.chart-month')).toHaveLength(2);
  });

  it('has a navigation tab next to the clock and no blocking axe violations', async () => {
    await renderApp(setup({ creditPoints: true }));
    await screen.findAllByText(money(70_000));
    await screen.findByRole('list', { name: t('dashboard.hours_week') });
    const nav = screen.getByRole('navigation', { name: t('nav.label') });
    const labels = within(nav).getAllByRole('link').map((l) => l.textContent);
    expect(labels.slice(0, 2)).toEqual([t('nav.clock'), t('nav.home')]);
    const results = await axe.run(document.documentElement, { rules: { 'color-contrast': { enabled: false } } });
    expect(results.violations.map((v) => v.id)).toEqual([]);
  });
});
