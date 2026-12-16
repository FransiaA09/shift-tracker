import { act, cleanup, fireEvent, render, screen } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { InstallBanner } from '../components/InstallBanner';
import { t } from '../i18n';
import { fakeInstallEvent } from '../test/setupDocument';
import { createInstallPromptStore } from './installPrompt';
import { registerServiceWorker } from './registerServiceWorker';

afterEach(() => {
  cleanup();
});

describe('install prompt store', () => {
  it('is unavailable until the browser fires beforeinstallprompt', async () => {
    const store = createInstallPromptStore(window);
    expect(store.getState().canInstall).toBe(false);
    expect(await store.promptInstall()).toBe('unavailable');
  });

  it('captures the event, prevents the mini-infobar and prompts once', async () => {
    const store = createInstallPromptStore(window);
    const fake = fakeInstallEvent('accepted');
    window.dispatchEvent(fake.event);
    expect(fake.event.defaultPrevented).toBe(true);
    expect(store.getState().canInstall).toBe(true);

    expect(await store.promptInstall()).toBe('accepted');
    expect(fake.promptCount()).toBe(1);
    expect(store.getState().canInstall).toBe(false);
    expect(await store.promptInstall()).toBe('unavailable');
  });

  it('hides the offer after appinstalled', () => {
    const store = createInstallPromptStore(window);
    window.dispatchEvent(fakeInstallEvent().event);
    window.dispatchEvent(new Event('appinstalled'));
    expect(store.getState()).toEqual({ canInstall: false, installed: true });
  });
});

describe('InstallBanner', () => {
  it('renders nothing without an install offer', () => {
    const { container } = render(<InstallBanner store={createInstallPromptStore(window)} />);
    expect(container.innerHTML).toBe('');
  });

  it('prompts on accept and disappears', async () => {
    const store = createInstallPromptStore(window);
    const fake = fakeInstallEvent('dismissed');
    render(<InstallBanner store={store} />);
    act(() => {
      window.dispatchEvent(fake.event);
    });
    await act(async () => {
      fireEvent.click(screen.getByRole('button', { name: t('install.accept') }));
      await Promise.resolve();
    });
    expect(fake.promptCount()).toBe(1);
    expect(screen.queryByRole('button', { name: t('install.accept') })).toBeNull();
  });

  it('can be dismissed for the session', () => {
    const store = createInstallPromptStore(window);
    render(<InstallBanner store={store} />);
    act(() => {
      window.dispatchEvent(fakeInstallEvent().event);
    });
    fireEvent.click(screen.getByRole('button', { name: t('install.dismiss') }));
    expect(screen.queryByRole('region', { name: t('install.region_label') })).toBeNull();
  });
});

describe('registerServiceWorker', () => {
  it('does nothing in development', () => {
    const register = vi.fn();
    const nav = { serviceWorker: { register } } as unknown as Navigator;
    expect(registerServiceWorker(nav, false)).toBeNull();
    expect(register).not.toHaveBeenCalled();
  });

  it('registers /sw.js at the root scope in production', () => {
    const register = vi.fn(() => Promise.resolve({} as ServiceWorkerRegistration));
    const nav = { serviceWorker: { register } } as unknown as Navigator;
    void registerServiceWorker(nav, true);
    expect(register).toHaveBeenCalledWith('/sw.js', { scope: '/' });
  });

  it('does nothing when service workers are unsupported', () => {
    expect(registerServiceWorker({} as Navigator, true)).toBeNull();
  });
});
