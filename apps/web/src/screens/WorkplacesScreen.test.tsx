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
});
