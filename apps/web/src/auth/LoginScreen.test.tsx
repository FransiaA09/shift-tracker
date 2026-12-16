import { cleanup, fireEvent, screen } from '@testing-library/react';
import axe from 'axe-core';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import { t } from '../i18n';
import { createFakeServer, workplaceFixture } from '../test/fakeServer';
import { renderApp } from '../test/renderApp';
import { applyRootAttributes } from '../test/setupDocument';

beforeEach(() => {
  applyRootAttributes(document);
  window.location.hash = '#/clock';
  localStorage.clear();
});

afterEach(() => {
  cleanup();
});

function signedOutServer() {
  const server = createFakeServer({ authed: false });
  server.state.workplaces.push(workplaceFixture());
  return server;
}

describe('sign-in', () => {
  it('shows the login screen without a session and no navigation', async () => {
    await renderApp(signedOutServer());
    expect(await screen.findByRole('heading', { name: t('auth.login_title') })).toBeTruthy();
    expect(screen.queryByRole('navigation')).toBeNull();
  });

  it('rejects a wrong password and signs in with the right one', async () => {
    const server = signedOutServer();
    await renderApp(server);
    await screen.findByRole('heading', { name: t('auth.login_title') });
    fireEvent.change(screen.getByLabelText(t('auth.username')), { target: { value: 'owner' } });
    fireEvent.change(screen.getByLabelText(t('auth.password')), { target: { value: 'wrong' } });
    fireEvent.click(screen.getByRole('button', { name: t('auth.login') }));
    expect(await screen.findByText(t('auth.error_invalid'))).toBeTruthy();
    fireEvent.change(screen.getByLabelText(t('auth.password')), { target: { value: 'correct horse' } });
    fireEvent.click(screen.getByRole('button', { name: t('auth.login') }));
    expect(await screen.findByRole('heading', { name: t('screens.clock.title') })).toBeTruthy();
    expect(screen.getByRole('navigation')).toBeTruthy();
  });

  it('recovers with the phrase and shows the new phrase once', async () => {
    const server = signedOutServer();
    await renderApp(server);
    fireEvent.click(await screen.findByRole('button', { name: t('auth.forgot') }));
    fireEvent.change(screen.getByLabelText(t('auth.username')), { target: { value: 'owner' } });
    fireEvent.change(screen.getByLabelText(t('auth.recovery_phrase')), { target: { value: 'alpha beta gamma' } });
    fireEvent.change(screen.getByLabelText(t('auth.new_password')), { target: { value: 'new pass 1' } });
    fireEvent.change(screen.getByLabelText(t('auth.confirm_password')), { target: { value: 'new pass 1' } });
    fireEvent.click(screen.getByRole('button', { name: t('auth.recover') }));
    expect(await screen.findByText('delta epsilon zeta')).toBeTruthy();
    expect(server.state.password).toBe('new pass 1');
    fireEvent.click(screen.getByRole('button', { name: t('auth.phrase_saved') }));
    expect(await screen.findByRole('navigation')).toBeTruthy();
    expect(screen.queryByRole('heading', { name: t('auth.login_title') })).toBeNull();
    expect(screen.queryByText('delta epsilon zeta')).toBeNull();
  });

  it('refuses a wrong phrase and mismatched passwords', async () => {
    await renderApp(signedOutServer());
    fireEvent.click(await screen.findByRole('button', { name: t('auth.forgot') }));
    fireEvent.change(screen.getByLabelText(t('auth.username')), { target: { value: 'owner' } });
    fireEvent.change(screen.getByLabelText(t('auth.recovery_phrase')), { target: { value: 'guess' } });
    fireEvent.change(screen.getByLabelText(t('auth.new_password')), { target: { value: 'a' } });
    fireEvent.change(screen.getByLabelText(t('auth.confirm_password')), { target: { value: 'b' } });
    fireEvent.click(screen.getByRole('button', { name: t('auth.recover') }));
    expect(screen.getByText(t('auth.error_mismatch'))).toBeTruthy();
    fireEvent.change(screen.getByLabelText(t('auth.confirm_password')), { target: { value: 'a' } });
    fireEvent.click(screen.getByRole('button', { name: t('auth.recover') }));
    expect(await screen.findByText(t('auth.error_phrase'))).toBeTruthy();
  });

  it('keeps working offline on a device that was signed in (clock queue)', async () => {
    localStorage.setItem('st.signed_in', '1');
    localStorage.setItem('st.workplaces_cache', JSON.stringify([workplaceFixture()]));
    const server = createFakeServer();
    server.state.online = false;
    await renderApp(server);
    expect(await screen.findByRole('button', { name: t('clock.hold_to_start') })).toBeTruthy();
  });

  it('signs out from settings', async () => {
    const server = createFakeServer();
    window.location.hash = '#/settings';
    await renderApp(server);
    await screen.findByText(t('settings.signed_in_as', { username: 'owner' }));
    fireEvent.click(screen.getByRole('button', { name: t('settings.logout') }));
    expect(await screen.findByRole('heading', { name: t('auth.login_title') })).toBeTruthy();
    expect(localStorage.getItem('st.signed_in')).toBeNull();
  });

  it('changes the password', async () => {
    const server = createFakeServer();
    window.location.hash = '#/settings';
    await renderApp(server);
    await screen.findByText(t('settings.signed_in_as', { username: 'owner' }));
    fireEvent.change(screen.getByLabelText(t('settings.current_password')), { target: { value: 'correct horse' } });
    fireEvent.change(screen.getByLabelText(t('auth.new_password')), { target: { value: 'n' } });
    fireEvent.change(screen.getByLabelText(t('auth.confirm_password')), { target: { value: 'n' } });
    fireEvent.click(screen.getByRole('button', { name: t('common.save') }));
    expect(await screen.findByText(t('settings.password_changed'))).toBeTruthy();
    expect(server.state.password).toBe('n');
  });

  it('login screen has no axe violations', async () => {
    await renderApp(signedOutServer());
    await screen.findByRole('heading', { name: t('auth.login_title') });
    const results = await axe.run(document.documentElement, { rules: { 'color-contrast': { enabled: false } } });
    expect(results.violations.map((v) => v.id)).toEqual([]);
  });
});
