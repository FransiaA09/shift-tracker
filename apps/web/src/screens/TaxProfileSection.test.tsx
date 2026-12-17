import { cleanup, fireEvent, screen } from '@testing-library/react';
import axe from 'axe-core';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { t } from '../i18n';
import { createFakeServer } from '../test/fakeServer';
import { renderApp } from '../test/renderApp';
import { applyRootAttributes } from '../test/setupDocument';

beforeEach(() => {
  applyRootAttributes(document);
  window.location.hash = '#/settings';
  localStorage.clear();
  vi.useFakeTimers({ shouldAdvanceTime: true, toFake: ['Date'] });
  vi.setSystemTime(new Date('2026-12-16T10:00:00Z'));
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
});

describe('tax profile', () => {
  it('stores credit points for the current tax year as hundredths', async () => {
    const server = createFakeServer();
    await renderApp(server);
    expect(await screen.findByText(t('tax_profile.not_entered'))).toBeTruthy();
    expect(screen.getByText(t('tax_profile.year', { year: 2026 }))).toBeTruthy();
    fireEvent.change(screen.getByLabelText(t('tax_profile.credit_points')), { target: { value: '2.25' } });
    fireEvent.click(screen.getByRole('button', { name: t('tax_profile.save') }));
    await screen.findByText(t('tax_profile.saved'));
    const put = server.state.calls.find((c) => c.method === 'PUT');
    expect(put).toEqual({ method: 'PUT', path: '/api/tax-profile/2026', body: { credit_points_hundredths: 225 } });
    expect(await screen.findByText('2.25')).toBeTruthy();
  });

  it('loads another year and clears a value with an empty field', async () => {
    const server = createFakeServer();
    server.state.taxProfiles.set(2025, 275);
    await renderApp(server);
    await screen.findByText(t('tax_profile.not_entered'));
    fireEvent.click(screen.getByRole('button', { name: t('tax_profile.previous_year') }));
    expect(await screen.findByDisplayValue('2.75')).toBeTruthy();
    fireEvent.change(screen.getByLabelText(t('tax_profile.credit_points')), { target: { value: '' } });
    fireEvent.click(screen.getByRole('button', { name: t('tax_profile.save') }));
    await screen.findByText(t('tax_profile.not_entered'));
    expect(server.state.taxProfiles.get(2025)).toBeNull();
  });

  it('rejects a malformed value without calling the server', async () => {
    const server = createFakeServer();
    await renderApp(server);
    await screen.findByText(t('tax_profile.not_entered'));
    fireEvent.change(screen.getByLabelText(t('tax_profile.credit_points')), { target: { value: '2.255' } });
    fireEvent.click(screen.getByRole('button', { name: t('tax_profile.save') }));
    expect(screen.getByText(t('tax_profile.error_invalid'))).toBeTruthy();
    expect(server.state.calls.some((c) => c.method === 'PUT')).toBe(false);
  });

  it('has no axe violations', async () => {
    const server = createFakeServer();
    await renderApp(server);
    await screen.findByText(t('tax_profile.not_entered'));
    vi.useRealTimers();
    const results = await axe.run(document.documentElement, { rules: { 'color-contrast': { enabled: false } } });
    expect(results.violations.map((v) => v.id)).toEqual([]);
  });
});
