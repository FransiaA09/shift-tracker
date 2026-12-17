import { cleanup, fireEvent, screen, waitFor, within } from '@testing-library/react';
import axe from 'axe-core';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { EstimateMonth, EstimateYear, MonthEstimate, WorkplaceLines } from '../api/types';
import { t } from '../i18n';
import { formatAgorot } from '../lib/money';
import { createFakeServer, workplaceFixture } from '../test/fakeServer';
import { renderApp } from '../test/renderApp';
import { applyRootAttributes } from '../test/setupDocument';

/** Testing Library collapses whitespace in the DOM text (Intl uses a no-break space). */
const money = (agorot: number): string => formatAgorot(agorot).replace(/\s+/g, ' ');

function lines(workplace_id: number, gross: number, income_tax: number, ni: number, health: number): WorkplaceLines {
  const total = income_tax + ni + health;
  return {
    workplace_id,
    hours_gross: gross,
    bonuses: 0,
    travel: { amount: 0, work_days: 0, cap: 0, over_cap: false, tax_treatment: { income_tax: true, national_insurance: true, health_tax: true } },
    gross,
    taxable_income: gross,
    national_insurance_base: gross,
    health_tax_base: gross,
    income_tax,
    national_insurance: ni,
    health_tax: health,
    total_deductions: total,
    net: gross - total,
    withholding: null,
  };
}

/** Figures are arbitrary fixture values; the UI must show them as given (no maths in the browser). */
function monthEstimate(model: 'combined' | 'per_employer', totals: Partial<MonthEstimate>, workplaces: WorkplaceLines[]): MonthEstimate {
  return {
    model,
    workplaces,
    gross: 1_000_000,
    taxable_income: 1_000_000,
    income_tax: 61_100,
    national_insurance: 32_200,
    health_tax: 33_300,
    total_deductions: 126_600,
    net: 873_400,
    combined: null,
    unverified_params: [],
    ...totals,
  };
}

function estimateFixture(patch: Partial<EstimateMonth> = {}): EstimateMonth {
  return {
    month: '2026-12',
    tax_year: 2026,
    credit_points_hundredths: 225,
    missing_inputs: [],
    inputs: [],
    combined_estimate: monthEstimate('combined', {}, [lines(1, 600_000, 36_600, 19_300, 20_000), lines(2, 400_000, 24_500, 12_900, 13_300)]),
    per_employer_estimate: null,
    per_employer_setup: null,
    params_version: '2026.2',
    unverified_params: [],
    ...patch,
  };
}

function setup() {
  const server = createFakeServer();
  server.state.workplaces.push(workplaceFixture(), workplaceFixture({ id: 2, name: 'Beta' }));
  server.state.estimate = estimateFixture();
  return server;
}

const netCard = async (): Promise<HTMLElement> => {
  const heading = await screen.findByRole('heading', { name: t('totals.net_title') });
  const card = heading.closest('article');
  if (card === null) {
    throw new Error('net card missing');
  }
  return card;
};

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

describe('net estimate', () => {
  it('shows the combined month estimate exactly as the server returned it, labelled as an estimate', async () => {
    const server = setup();
    server.state.taxProfiles.set(2026, 225);
    await renderApp(server);
    const card = await netCard();
    expect(await within(card).findByText(money(873_400))).toBeTruthy();
    for (const v of [1_000_000, 61_100, 32_200, 33_300, 126_600]) {
      expect(within(card).getByText(money(v))).toBeTruthy();
    }
    expect(within(card).getByText(t('estimate.notice'))).toBeTruthy();
    expect(within(card).getAllByText(t('estimate.net')).length).toBeGreaterThan(0);
    // Every figure is isolated for bidi.
    expect(within(card).getByText(money(873_400)).tagName).toBe('BDI');
    // No per-employer toggle without a main employer.
    expect(within(card).queryByRole('button', { name: t('estimate.view_per_employer') })).toBeNull();
    // Per-workplace split (collapsible).
    expect(within(card).getByText(t('estimate.by_workplace'))).toBeTruthy();
    expect(within(card).getByRole('heading', { name: 'Beta' })).toBeTruthy();
    expect(within(card).getByText(money(400_000 - 50_700))).toBeTruthy();
    expect(server.state.calls.map((c) => c.path)).toContain('/api/estimate?month=2026-12');
  });

  it('asks for credit points with a link to settings and shows no figure', async () => {
    const server = setup();
    await renderApp(server);
    const card = await netCard();
    expect(await within(card).findByText(t('estimate.missing_credit_points', { year: 2026 }))).toBeTruthy();
    expect(within(card).getByRole('link', { name: t('estimate.missing_link') }).getAttribute('href')).toBe('#/settings');
    expect(within(card).queryByText('₪', { exact: false })).toBeNull();
    expect(card.textContent.replace('2026', '')).not.toMatch(/\d/);
  });

  it('updates the estimate after the credit points change in settings (no stale cache)', async () => {
    const server = setup();
    await renderApp(server);
    const card = await netCard();
    await within(card).findByText(t('estimate.missing_credit_points', { year: 2026 }));

    window.location.hash = '#/settings';
    fireEvent(window, new HashChangeEvent('hashchange'));
    fireEvent.change(await screen.findByLabelText(t('tax_profile.credit_points')), { target: { value: '2.25' } });
    fireEvent.click(screen.getByRole('button', { name: t('tax_profile.save') }));
    await screen.findByText(t('tax_profile.saved'));

    window.location.hash = '#/reports';
    fireEvent(window, new HashChangeEvent('hashchange'));
    const again = await netCard();
    expect(await within(again).findByText(money(873_400))).toBeTruthy();
    expect(server.state.calls.filter((c) => c.path === '/api/estimate?month=2026-12')).toHaveLength(2);
  });

  it('switches between the combined and per-employer views', async () => {
    const server = setup();
    server.state.taxProfiles.set(2026, 225);
    server.state.estimate = estimateFixture({
      per_employer_estimate: monthEstimate('per_employer', { income_tax: 150_000, total_deductions: 215_500, net: 784_500 }, [
        lines(1, 600_000, 30_000, 19_300, 20_000),
        lines(2, 400_000, 120_000, 12_900, 13_300),
      ]),
      per_employer_setup: { main_workplace_id: 1, secondary: 'max_rate' },
    });
    await renderApp(server);
    const card = await netCard();
    await within(card).findByText(money(873_400));
    expect(within(card).getByText(t('estimate.combined_hint'))).toBeTruthy();
    const perEmployer = within(card).getByRole('button', { name: t('estimate.view_per_employer') });
    expect(perEmployer.getAttribute('aria-pressed')).toBe('false');
    fireEvent.click(perEmployer);
    expect(perEmployer.getAttribute('aria-pressed')).toBe('true');
    expect(within(card).getByText(money(784_500))).toBeTruthy();
    expect(within(card).queryByText(money(873_400))).toBeNull();
    expect(within(card).getByText(t('estimate.per_employer_hint'))).toBeTruthy();
    expect(within(card).getByText(t('estimate.main_employer'))).toBeTruthy();
    fireEvent.click(within(card).getByRole('button', { name: t('estimate.view_combined') }));
    expect(within(card).getByText(money(873_400))).toBeTruthy();
  });

  it('notes unverified parameters in one quiet line', async () => {
    const server = setup();
    server.state.taxProfiles.set(2026, 225);
    server.state.estimate = estimateFixture({ unverified_params: ['tax.brackets'] });
    await renderApp(server);
    const card = await netCard();
    const note = await within(card).findByText(t('estimate.unverified'));
    expect(note.getAttribute('role')).toBeNull();
    expect(note.className).toBe('hint');
  });

  it('shows the annual estimate with the months and the expected refund', async () => {
    const server = setup();
    server.state.taxProfiles.set(2026, 225);
    const year: EstimateYear = {
      year: 2026,
      credit_points_hundredths: 225,
      missing_inputs: [],
      months: [
        { month: '2026-11', gross: 900_000, taxable_income: 900_000, income_tax: 50_000, national_insurance: 30_000, health_tax: 31_000, total_deductions: 111_000, net: 789_000 },
        { month: '2026-12', gross: 1_000_000, taxable_income: 1_000_000, income_tax: 61_100, national_insurance: 32_200, health_tax: 33_300, total_deductions: 126_600, net: 873_400 },
      ],
      annual_estimate: {
        months: 2,
        liability: { period: 'annual', taxable_income: 1_900_000, estimated_tax: 100_000, credit_points: 225 },
        withheld: 111_100,
        difference: -11_100,
        outcome: 'expected_refund',
        unverified_params: [],
      },
      params_version: '2026.2',
      unverified_params: [],
    };
    server.state.estimateYear = year;
    await renderApp(server);
    await netCard();
    const toggle = screen.getByRole('button', { name: t('estimate.year_show', { year: 2026 }) });
    expect(server.state.calls.some((c) => c.path.startsWith('/api/estimate/year'))).toBe(false);
    fireEvent.click(toggle);
    expect(toggle.getAttribute('aria-expanded')).toBe('true');
    expect(await screen.findByText(t('estimate.year_title', { year: 2026 }))).toBeTruthy();
    expect(screen.getByText(money(789_000))).toBeTruthy();
    expect(screen.getByText(t('estimate.year_refund'))).toBeTruthy();
    expect(screen.getByText(money(11_100))).toBeTruthy();
    expect(screen.queryByText(t('estimate.year_balance_due'))).toBeNull();
    expect(server.state.calls.map((c) => c.path)).toContain('/api/estimate/year?year=2026');
  });

  it('asks for credit points in the annual view too', async () => {
    const server = setup();
    await renderApp(server);
    await netCard();
    fireEvent.click(screen.getByRole('button', { name: t('estimate.year_show', { year: 2026 }) }));
    await waitFor(() => {
      expect(screen.getAllByText(t('estimate.missing_credit_points', { year: 2026 }))).toHaveLength(2);
    });
  });

  it('maps params_not_available to a Hebrew message', async () => {
    const server = setup();
    server.state.taxProfiles.set(2026, 225);
    const original = server.fetch;
    server.fetch = (input, init) =>
      input.startsWith('/api/estimate')
        ? Promise.resolve(new Response(JSON.stringify({ error: 'params_not_available', message: 'x' }), { status: 422 }))
        : original(input, init);
    await renderApp(server);
    const card = await netCard();
    expect(await within(card).findByText(t('errors.params_not_available'))).toBeTruthy();
  });

  it('has no axe violations', async () => {
    const server = setup();
    server.state.taxProfiles.set(2026, 225);
    await renderApp(server);
    const card = await netCard();
    await within(card).findByText(money(873_400));
    vi.useRealTimers();
    const results = await axe.run(document.documentElement, { rules: { 'color-contrast': { enabled: false } } });
    expect(results.violations.map((v) => v.id)).toEqual([]);
  });
});
