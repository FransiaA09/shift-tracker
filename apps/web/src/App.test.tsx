import { act, cleanup, fireEvent, screen, within } from '@testing-library/react';
import axe from 'axe-core';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import { t } from './i18n';
import { ROUTES } from './routes';
import { createInstallPromptStore } from './pwa/installPrompt';
import { INDEX_HTML, applyRootAttributes, fakeInstallEvent } from './test/setupDocument';
import { createFakeServer, workplaceFixture } from './test/fakeServer';
import { renderApp } from './test/renderApp';

function server() {
  const s = createFakeServer();
  s.state.workplaces.push(workplaceFixture());
  return s;
}

function navigateTo(hash: string): void {
  act(() => {
    window.location.hash = hash;
    window.dispatchEvent(new HashChangeEvent('hashchange'));
  });
}

beforeEach(() => {
  applyRootAttributes(document);
  window.location.hash = '';
  localStorage.clear();
});

afterEach(() => {
  cleanup();
});

describe('RTL root', () => {
  it('index.html declares <html lang="he" dir="rtl">', () => {
    const parsed = new DOMParser().parseFromString(INDEX_HTML, 'text/html');
    expect(parsed.documentElement.getAttribute('lang')).toBe('he');
    expect(parsed.documentElement.getAttribute('dir')).toBe('rtl');
  });

  it('no component sets dir on its own', async () => {
    const { container } = await renderApp(server());
    await screen.findByRole('navigation');
    expect(container.querySelectorAll('[dir]')).toHaveLength(0);
    expect(document.documentElement.dir).toBe('rtl');
  });
});

describe('navigation', () => {
  it('renders one link per planned screen, in order, with Hebrew labels', async () => {
    await renderApp(server());
    await screen.findByRole('navigation');
    const nav = screen.getByRole('navigation', { name: t('nav.label') });
    const links = within(nav).getAllByRole('link');
    expect(links.map((link) => link.textContent)).toEqual([
      t('nav.clock'),
      t('nav.home'),
      t('nav.calendar'),
      t('nav.workplaces'),
      t('nav.reports'),
      t('nav.settings'),
    ]);
    expect(links.map((link) => link.getAttribute('href'))).toEqual(ROUTES.map((route) => route.hash));
  });

  it('opens on the clock and marks it as the current page', async () => {
    await renderApp(server());
    await screen.findByRole('navigation');
    expect(screen.getByRole('heading', { level: 1 }).textContent).toBe(t('screens.clock.title'));
    expect(screen.getByRole('link', { name: t('nav.clock') }).getAttribute('aria-current')).toBe('page');
  });

  it('switches screens on hash change and moves focus to the new heading', async () => {
    await renderApp(server());
    await screen.findByRole('navigation');
    navigateTo('#/reports');
    const heading = screen.getByRole('heading', { level: 1 });
    expect(heading.textContent).toBe(t('screens.reports.title'));
    expect(document.activeElement).toBe(heading);
    expect(screen.getByRole('link', { name: t('nav.reports') }).getAttribute('aria-current')).toBe('page');
    expect(screen.getByRole('link', { name: t('nav.clock') }).getAttribute('aria-current')).toBeNull();
  });

  it('falls back to the clock for an unknown hash', async () => {
    await renderApp(server());
    await screen.findByRole('navigation');
    navigateTo('#/nowhere');
    expect(screen.getByRole('heading', { level: 1 }).textContent).toBe(t('screens.clock.title'));
  });

  it('shows the estimate notice', async () => {
    await renderApp(server());
    await screen.findByRole('navigation');
    expect(screen.getByText(t('app.estimate_notice'))).toBeTruthy();
  });
});

describe('accessibility (axe-core)', () => {
  async function violationsFor(container: Element) {
    const results = await axe.run(container, {
      // jsdom has no layout or canvas; colour contrast is checked in the browser pass (T5.2).
      rules: { 'color-contrast': { enabled: false } },
    });
    return results.violations;
  }

  it('the shell has no critical or serious violations on every screen', async () => {
    await renderApp(server());
    await screen.findByRole('navigation');
    for (const route of ROUTES) {
      navigateTo(route.hash);
      const violations = await violationsFor(document.documentElement);
      const blocking = violations.filter((v) => v.impact === 'critical' || v.impact === 'serious');
      expect(blocking.map((v) => `${route.id}: ${v.id}`)).toEqual([]);
    }
  });

  it('the shell with the install banner has no violations at all', async () => {
    const store = createInstallPromptStore(window);
    await renderApp(server(), { installStore: store });
    await screen.findByRole('navigation');
    act(() => {
      window.dispatchEvent(fakeInstallEvent().event);
    });
    expect(screen.getByRole('button', { name: t('install.accept') })).toBeTruthy();
    const violations = await violationsFor(document.documentElement);
    expect(violations.map((v) => `${v.id} (${String(v.impact)})`)).toEqual([]);
  });

  it('the skip link targets the main landmark', async () => {
    await renderApp(server());
    await screen.findByRole('navigation');
    const skip = screen.getByRole('link', { name: t('app.skip_to_content') });
    expect(skip.getAttribute('href')).toBe('#main');
    expect(screen.getByRole('main').id).toBe('main');
    fireEvent.click(skip);
  });
});
