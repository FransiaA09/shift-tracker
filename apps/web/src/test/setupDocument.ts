import { readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import he from '../he.json';
import { lookup } from '../i18n';

export const INDEX_HTML = readFileSync(join(dirname(fileURLToPath(import.meta.url)), '..', '..', 'index.html'), 'utf8');

/** Fills {{he:key}} placeholders the way build/pwa-shell.ts does at build time. */
export function fillTemplate(html: string): string {
  return html.replace(/\{\{he:([\w.]+)\}\}/g, (_m, key: string) => lookup(he, key) ?? `MISSING:${key}`);
}

/** Copies lang, dir and the title from index.html onto the test document, so tests see the real root. */
export function applyRootAttributes(doc: Document): void {
  const parsed = new DOMParser().parseFromString(fillTemplate(INDEX_HTML), 'text/html');
  doc.title = parsed.title;
  for (const name of ['lang', 'dir']) {
    const value = parsed.documentElement.getAttribute(name);
    if (value !== null) {
      doc.documentElement.setAttribute(name, value);
    }
  }
}

/** Minimal fake of Chrome's beforeinstallprompt event. */
export function fakeInstallEvent(outcome: 'accepted' | 'dismissed' = 'accepted') {
  const event = new Event('beforeinstallprompt', { cancelable: true });
  let prompted = 0;
  Object.assign(event, {
    prompt: () => {
      prompted += 1;
      return Promise.resolve();
    },
    userChoice: Promise.resolve({ outcome, platform: 'web' }),
  });
  return { event, promptCount: () => prompted };
}
