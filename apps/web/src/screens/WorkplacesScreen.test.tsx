import { cleanup, fireEvent, screen, waitFor, within } from '@testing-library/react';
import axe from 'axe-core';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import { t } from '../i18n';
import { createFakeServer, workplaceFixture } from '../test/fakeServer';
import { renderApp } from '../test/renderApp';
import { applyRootAttributes } from '../test/setupDocument';

beforeEach(() => {
  applyRootAttributes(document);
  window.location.hash = '#/workplaces';
  localStorage.clear();
});

afterEach(() => {
  cleanup();
});

describe('workplaces screen', () => {
  it('adds a workplace with schedule type, colour and first rate; warns below minimum wage (server flag)', async () => {
    const server = createFakeServer({ minimumRateAgorot: 3500 });
    await renderApp(server);
    fireEvent.click(await screen.findByRole('button', { name: t('workplaces.add') }));
    fireEvent.change(screen.getByLabelText(t('workplaces.name')), { target: { value: 'Night Co' } });
    fireEvent.change(screen.getByLabelText(t('workplaces.colour')), { target: { value: '#2e7d32' } });
    fireEvent.click(screen.getByLabelText(t('workplaces.schedule_day_five_day')));
    expect(screen.getByLabelText<HTMLInputElement>(t('workplaces.week_days_value', { days: 6 })).disabled).toBe(true);
    fireEvent.change(screen.getByLabelText(t('workplaces.start_date')), { target: { value: '2026-01-01' } });
    fireEvent.change(screen.getByLabelText(t('workplaces.initial_rate')), { target: { value: '30.50' } });
    fireEvent.click(screen.getByRole('button', { name: t('common.save') }));

    const card = (await screen.findByRole('heading', { name: 'Night Co' })).closest('article');
    if (card === null) {
      throw new Error('card missing');
    }
    expect(within(card).getByText(t('workplaces.below_minimum_wage'))).toBeTruthy();
    const created = server.state.calls.find((c) => c.method === 'POST' && c.path === '/api/workplaces');
    expect(created?.body).toMatchObject({ name: 'Night Co', colour: '#2e7d32', schedule_type: 'day_five_day', week_days: 5, start_date: '2026-01-01' });
    const rate = server.state.calls.find((c) => c.method === 'POST' && c.path.endsWith('/rates'));
    expect(rate?.body).toEqual({ effective_from: '2026-01-01', hourly_rate_agorot: 3050 });
  });

  it('edits a workplace', async () => {
    const server = createFakeServer();
    server.state.workplaces.push(workplaceFixture());
    await renderApp(server);
    fireEvent.click(await screen.findByRole('button', { name: t('common.edit') }));
    const name = screen.getByLabelText(t('workplaces.name'));
    fireEvent.change(name, { target: { value: 'Alpha 2' } });
    fireEvent.click(screen.getByLabelText(t('workplaces.travel_enabled')));
    fireEvent.change(screen.getByLabelText(t('workplaces.travel_monthly')), { target: { value: '225' } });
    fireEvent.click(screen.getByRole('button', { name: t('common.save') }));
    await screen.findByRole('heading', { name: 'Alpha 2' });
    const put = server.state.calls.find((c) => c.method === 'PUT');
    expect(put?.body).toMatchObject({ name: 'Alpha 2', travel_enabled: true, travel_monthly_agorot: 22_500, schedule_type: 'shift_based' });
  });

  it('adds a rate from an effective date and refreshes the warning', async () => {
    const server = createFakeServer({ minimumRateAgorot: 3500 });
    server.state.workplaces.push(workplaceFixture());
    server.state.rates.set(1, [{ effective_from: '2025-01-01', hourly_rate_agorot: 5000 }]);
    await renderApp(server);
    fireEvent.click(await screen.findByRole('button', { name: t('workplaces.rates') }));
    await screen.findByRole('table');
    fireEvent.change(screen.getByLabelText(t('workplaces.effective_from')), { target: { value: '2026-02-01' } });
    fireEvent.change(screen.getByLabelText(t('workplaces.hourly_rate')), { target: { value: '30' } });
    fireEvent.click(screen.getByRole('button', { name: t('workplaces.add_rate') }));
    await screen.findByText(t('workplaces.rate_added'));
    await screen.findByText(t('workplaces.below_minimum_wage'));
    await waitFor(() => {
      expect(screen.getAllByRole('row')).toHaveLength(3);
    });
    expect(server.state.rates.get(1)).toContainEqual({ effective_from: '2026-02-01', hourly_rate_agorot: 3000 });
  });

  it('archives a workplace after a confirm step', async () => {
    const server = createFakeServer();
    server.state.workplaces.push(workplaceFixture());
    await renderApp(server);
    fireEvent.click(await screen.findByRole('button', { name: t('workplaces.archive') }));
    expect(server.state.workplaces[0]?.archived).toBe(false);
    fireEvent.click(screen.getByRole('button', { name: t('workplaces.confirm_archive') }));
    await screen.findByText(t('workplaces.archived_title', { count: 1 }));
    expect(server.state.workplaces[0]?.archived).toBe(true);
  });

  it('rejects a malformed amount without calling the server', async () => {
    const server = createFakeServer();
    await renderApp(server);
    fireEvent.click(await screen.findByRole('button', { name: t('workplaces.add') }));
    fireEvent.change(screen.getByLabelText(t('workplaces.name')), { target: { value: 'X' } });
    fireEvent.change(screen.getByLabelText(t('workplaces.initial_rate')), { target: { value: '12.345' } });
    fireEvent.click(screen.getByRole('button', { name: t('common.save') }));
    expect(screen.getByText(t('workplaces.error_number'))).toBeTruthy();
    expect(server.state.calls.some((c) => c.method === 'POST')).toBe(false);
  });

  it('has no axe violations in the list and the form', async () => {
    const server = createFakeServer({ minimumRateAgorot: 9000 });
    server.state.workplaces.push(workplaceFixture());
    server.state.rates.set(1, [{ effective_from: '2025-01-01', hourly_rate_agorot: 5000 }]);
    await renderApp(server);
    await screen.findByText(t('workplaces.below_minimum_wage'));
    const run = async () => (await axe.run(document.documentElement, { rules: { 'color-contrast': { enabled: false } } })).violations.map((v) => v.id);
    expect(await run()).toEqual([]);
    fireEvent.click(screen.getByRole('button', { name: t('workplaces.add') }));
    expect(await run()).toEqual([]);
  });
  it("saves the owner's contract terms as basis points and minutes", async () => {
    const server = createFakeServer();
    await renderApp(server);
    fireEvent.click(await screen.findByRole('button', { name: t('workplaces.add') }));
    fireEvent.change(screen.getByLabelText(t('workplaces.name')), { target: { value: 'Guard Co' } });
    fireEvent.change(screen.getByLabelText(t('workplaces.start_date')), { target: { value: '2026-01-01' } });
    const set = (label: string, value: string): void => {
      fireEvent.change(screen.getByLabelText(label), { target: { value } });
    };
    set(t('workplaces.contract.rest_start_day'), '5');
    set(t('workplaces.contract.rest_start_time'), '16:00');
    set(t('workplaces.contract.rest_end_day'), '0');
    set(t('workplaces.contract.rest_end_time'), '04:00');
    set(t('workplaces.contract.ot_first'), '125');
    set(t('workplaces.contract.tier_split'), '2');
    set(t('workplaces.contract.ot_second'), '150');
    set(t('workplaces.contract.rest_rate'), '150');
    set(t('workplaces.contract.rest_ot_first'), '175');
    set(t('workplaces.contract.rest_ot_second'), '200');
    set(t('workplaces.contract.weekly_limit'), '42');
    fireEvent.click(screen.getByLabelText(t('workplaces.contract.weekly_counts_all_hours')));
    set(t('workplaces.contract.night_standard'), '8');
    fireEvent.click(screen.getByRole('button', { name: t('common.save') }));
    await screen.findByRole('heading', { name: 'Guard Co' });

    const created = server.state.calls.find((c) => c.method === 'POST' && c.path === '/api/workplaces');
    expect(created?.body).toMatchObject({
      rest_window: { start_day: 5, start_minute: 960, end_day: 0, end_minute: 240 },
      weekly_counts_all_hours: true,
      night_day_standard_minutes: 480,
      pay_rules: [
        { kind: 'daily_overtime', after_minutes: 0, percent_bp: 12_500 },
        { kind: 'daily_overtime', after_minutes: 120, percent_bp: 15_000 },
        { kind: 'weekly_overtime', after_minutes: 2520, percent_bp: 0 },
        { kind: 'rest_day', after_minutes: null, percent_bp: 15_000 },
        { kind: 'rest_overtime', after_minutes: 0, percent_bp: 17_500 },
        { kind: 'rest_overtime', after_minutes: 120, percent_bp: 20_000 },
      ],
    });
  });

  it('editing keeps contract terms and rules the form does not manage', async () => {
    const server = createFakeServer();
    const rules = [
      { kind: 'night' as const, after_minutes: null, percent_bp: 2000 },
      { kind: 'daily_overtime' as const, after_minutes: 0, percent_bp: 12_500 },
      { kind: 'daily_overtime' as const, after_minutes: 120, percent_bp: 15_000 },
      { kind: 'weekly_overtime' as const, after_minutes: 2520, percent_bp: 0 },
      { kind: 'rest_overtime' as const, after_minutes: 0, percent_bp: 17_500 },
    ];
    server.state.workplaces.push(
      workplaceFixture({
        daily_standard_before_rest_minutes: 516,
        rest_window: { start_day: 5, start_minute: 960, end_day: 0, end_minute: 240 },
        weekly_counts_all_hours: true,
        night_day_standard_minutes: 510,
        pay_rules: rules,
      }),
    );
    await renderApp(server);
    fireEvent.click(await screen.findByRole('button', { name: t('common.edit') }));
    expect(screen.getByLabelText<HTMLInputElement>(t('workplaces.contract.before_rest')).value).toBe('8.6');
    expect(screen.getByLabelText<HTMLSelectElement>(t('workplaces.contract.rest_start_day')).value).toBe('5');
    expect(screen.getByLabelText<HTMLInputElement>(t('workplaces.contract.rest_end_time')).value).toBe('04:00');
    expect(screen.getByLabelText<HTMLInputElement>(t('workplaces.contract.ot_second')).value).toBe('150');
    expect(screen.getByLabelText<HTMLInputElement>(t('workplaces.contract.weekly_limit')).value).toBe('42');
    expect(screen.getByLabelText<HTMLInputElement>(t('workplaces.contract.night_standard')).value).toBe('8.5');
    fireEvent.click(screen.getByRole('button', { name: t('common.save') }));
    await screen.findByRole('heading', { name: 'Alpha' });
    const put = server.state.calls.find((c) => c.method === 'PUT');
    expect(put?.body).toMatchObject({
      daily_standard_before_rest_minutes: 516,
      rest_window: { start_day: 5, start_minute: 960, end_day: 0, end_minute: 240 },
      weekly_counts_all_hours: true,
      night_day_standard_minutes: 510,
      pay_rules: rules,
    });
  });

  it('rejects an incomplete rest window', async () => {
    const server = createFakeServer();
    await renderApp(server);
    fireEvent.click(await screen.findByRole('button', { name: t('workplaces.add') }));
    fireEvent.change(screen.getByLabelText(t('workplaces.name')), { target: { value: 'X' } });
    fireEvent.change(screen.getByLabelText(t('workplaces.contract.rest_start_day')), { target: { value: '5' } });
    fireEvent.click(screen.getByRole('button', { name: t('common.save') }));
    expect(await screen.findByText(t('workplaces.contract.error_incomplete'))).toBeTruthy();
    expect(server.state.calls.some((c) => c.method === 'POST' && c.path === '/api/workplaces')).toBe(false);
  });
  it('changes the hourly rate from the edit form, from a chosen date', async () => {
    const server = createFakeServer();
    server.state.workplaces.push(workplaceFixture());
    server.state.rates.set(1, [{ effective_from: '2025-01-01', hourly_rate_agorot: 5000 }]);
    await renderApp(server);
    fireEvent.click(await screen.findByRole('button', { name: t('common.edit') }));
    const rate = screen.getByLabelText<HTMLInputElement>(t('workplaces.hourly_rate'));
    expect(rate.value).toBe('50.00');
    fireEvent.change(rate, { target: { value: '55.5' } });
    fireEvent.change(screen.getByLabelText(t('workplaces.rate_from')), { target: { value: '2026-12-01' } });
    fireEvent.click(screen.getByRole('button', { name: t('common.save') }));
    await waitFor(() => {
      expect(server.state.rates.get(1)).toContainEqual({ effective_from: '2026-12-01', hourly_rate_agorot: 5550 });
    });
  });

  it('edits and deletes a rate in the history', async () => {
    const server = createFakeServer();
    server.state.workplaces.push(workplaceFixture());
    server.state.rates.set(1, [
      { effective_from: '2025-01-01', hourly_rate_agorot: 5000 },
      { effective_from: '2026-01-01', hourly_rate_agorot: 5200 },
    ]);
    await renderApp(server);
    fireEvent.click(await screen.findByRole('button', { name: t('workplaces.rates') }));
    await screen.findByRole('table');
    // Newest first: the first edit button is the 2026 row.
    const [editNewest] = screen.getAllByRole('button', { name: t('common.edit') });
    if (editNewest === undefined) throw new Error('no edit button');
    fireEvent.click(editNewest);
    fireEvent.change(screen.getByDisplayValue('52.00'), { target: { value: '53' } });
    fireEvent.click(screen.getByRole('button', { name: t('common.save') }));
    await screen.findByText(t('workplaces.rate_saved'));
    expect(server.state.rates.get(1)).toContainEqual({ effective_from: '2026-01-01', hourly_rate_agorot: 5300 });
    const deleteOldest = screen.getAllByRole('button', { name: t('common.delete') })[1];
    if (deleteOldest === undefined) throw new Error('no delete button');
    fireEvent.click(deleteOldest);
    await screen.findByText(t('workplaces.rate_deleted'));
    expect(server.state.rates.get(1)).toEqual([{ effective_from: '2026-01-01', hourly_rate_agorot: 5300 }]);
  });

  it('saves the net-estimate flags; only one workplace is the main employer', async () => {
    const server = createFakeServer();
    server.state.workplaces.push(workplaceFixture({ main_employer: true }), workplaceFixture({ id: 2, name: 'Beta' }));
    await renderApp(server);
    expect(await screen.findAllByText(t('workplaces.main_employer_badge'))).toHaveLength(1);
    const beta = screen.getByRole('heading', { name: /Beta/ }).closest('article');
    if (beta === null) throw new Error('card missing');
    fireEvent.click(within(beta).getByRole('button', { name: t('common.edit') }));
    const ni = screen.getByLabelText<HTMLInputElement>(t('workplaces.ni_enabled'));
    expect(ni.checked).toBe(true);
    fireEvent.click(ni);
    fireEvent.click(screen.getByLabelText(t('workplaces.health_enabled')));
    fireEvent.click(screen.getByLabelText(t('workplaces.shift_work_credit')));
    fireEvent.click(screen.getByLabelText(t('workplaces.main_employer')));
    fireEvent.click(screen.getByRole('button', { name: t('common.save') }));
    await screen.findByRole('heading', { name: /Beta/ });
    const put = server.state.calls.find((c) => c.method === 'PUT');
    expect(put?.body).toMatchObject({ ni_enabled: false, health_enabled: false, shift_work_credit_enabled: true, main_employer: true });
    // Travel untouched: the amount is left out so the server keeps the history.
    expect(put?.body).not.toHaveProperty('travel_monthly_agorot');
    await waitFor(() => {
      const badges = screen.getAllByText(t('workplaces.main_employer_badge'));
      expect(badges).toHaveLength(1);
      expect(badges[0]?.closest('article')?.textContent).toContain('Beta');
    });
  });

  it('adds, edits and deletes travel amounts in the history (0 allowed)', async () => {
    const server = createFakeServer();
    server.state.workplaces.push(workplaceFixture({ travel_enabled: true }));
    server.state.travel.set(1, [{ effective_from: '2025-01-01', monthly_amount_agorot: 20_000 }]);
    await renderApp(server);
    fireEvent.click(await screen.findByRole('button', { name: t('workplaces.travel_history') }));
    await screen.findByRole('table');
    expect(screen.getByText(t('workplaces.travel_history_hint'))).toBeTruthy();
    fireEvent.change(screen.getByLabelText(t('workplaces.effective_from')), { target: { value: '2026-06-01' } });
    fireEvent.change(screen.getByLabelText(t('workplaces.travel_monthly')), { target: { value: '0' } });
    fireEvent.click(screen.getByRole('button', { name: t('workplaces.add_travel') }));
    await screen.findByText(t('workplaces.travel_added'));
    expect(server.state.travel.get(1)).toContainEqual({ effective_from: '2026-06-01', monthly_amount_agorot: 0 });
    await waitFor(() => {
      expect(screen.getAllByRole('row')).toHaveLength(3);
    });

    // Newest first: the second edit button is the 2025 row.
    const editOldest = screen.getAllByRole('button', { name: t('common.edit') })[1];
    if (editOldest === undefined) throw new Error('no edit button');
    fireEvent.click(editOldest);
    fireEvent.change(screen.getByDisplayValue('200.00'), { target: { value: '250' } });
    fireEvent.click(screen.getByRole('button', { name: t('common.save') }));
    await screen.findByText(t('workplaces.travel_saved'));
    expect(server.state.travel.get(1)).toContainEqual({ effective_from: '2025-01-01', monthly_amount_agorot: 25_000 });

    const deleteNewest = screen.getAllByRole('button', { name: t('common.delete') })[0];
    if (deleteNewest === undefined) throw new Error('no delete button');
    fireEvent.click(deleteNewest);
    await screen.findByText(t('workplaces.travel_deleted'));
    expect(server.state.travel.get(1)).toEqual([{ effective_from: '2025-01-01', monthly_amount_agorot: 25_000 }]);
  });

  it('shows the travel amount in force on the card and starts the history on create', async () => {
    const server = createFakeServer();
    await renderApp(server);
    fireEvent.click(await screen.findByRole('button', { name: t('workplaces.add') }));
    fireEvent.change(screen.getByLabelText(t('workplaces.name')), { target: { value: 'Bus Co' } });
    fireEvent.change(screen.getByLabelText(t('workplaces.start_date')), { target: { value: '2026-03-01' } });
    fireEvent.click(screen.getByLabelText(t('workplaces.travel_enabled')));
    fireEvent.change(screen.getByLabelText(t('workplaces.travel_monthly')), { target: { value: '213' } });
    fireEvent.click(screen.getByRole('button', { name: t('common.save') }));
    const card = (await screen.findByRole('heading', { name: 'Bus Co' })).closest('article');
    if (card === null) throw new Error('card missing');
    expect(within(card).getByText(t('workplaces.travel_current'), { exact: false })).toBeTruthy();
    expect(server.state.travel.get(101)).toEqual([{ effective_from: '2026-03-01', monthly_amount_agorot: 21_300 }]);
  });
});
